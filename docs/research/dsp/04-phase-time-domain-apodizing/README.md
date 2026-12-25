# Topic 04: the time domain of reconstruction filters (phase, ringing, apodizing, and the filter families built on them)

An upsampling player rebuilds the waveform between a recording's samples with a low-pass filter. The filter's
magnitude decides what frequencies come out; this topic is about everything else: where in time the filter puts its
response (phase: linear, minimum, intermediate), how long and at what frequency it "rings" around a transient, why a
recording already contains the ringing of the filter that made it, and the families of filters built to change that:
apodizing filters (Craven, Meridian, HQPlayer's "Apod"), slow and short filters (Ayre, dCS, MQA, Wadia), NOS
(no filter), Gaussian and other "time-frequency optimal" filters, and the menus on DAC chips. It matters to us
because the two million-tap filters our chain uses (HQPlayer's sinc-Mx and sinc-Ll) sit at one extreme of this space, every choice here is
a trade that can be computed exactly, and the trade at 44.1k is different from the trade at 88.2k and above.
Audibility is topic 05's; design methods topic 02's; code of SoX/r8brain topic 03's; MQA's folding and ADC filters topic 12's.

## The ten things to know

1. **Ringing is a tone at the centre of the transition band, and the transition sets its length, not the tap
   count.** `h(t) = 2f_c·sinc(2f_c t)·G(t)`; the envelope is the inverse transform of the transition shape over πt,
   its length ~1/(transition width), its tail law the shape's smoothness; ramp-like transitions beat at their two
   edges. Gibbs is fixed with it: every linear-phase sharp low-pass overshoots a step by ≈ 8.9 % whatever its length, minimum
   phase 21-24 % (after the edge). Non-negative kernels (ZOH, B-splines, Gaussian) never overshoot, at an exact price: if
   they also remove all images of a 44.1k source they are at least 6 dB down from 11 kHz up. [`ringing-and-gibbs.md` §1-4]
2. **Ringing appears only in proportion to the signal's energy inside the transition band**, and a 44.1k recording
   usually already carries its ADC's or SRC's ring there; a single-sample impulse test is a severe case, not the typical one (a 20 kHz burst
   is worse, music is milder). **Measured on a local library** (164 tracks): 80 % have signal at 22 kHz and 90 % at 21.0 kHz, a median 55 dB below their 1 kHz
   density; 70 % have no sharp edge, 24 % one at 20.5-21.5 kHz. [`ringing-and-gibbs.md` §5-6, §8]
3. **Our long filters, as measured from outside** [sautium-atlas]: sinc-Mx is 3 dB down at 21.024 kHz, at least 148
   dB at 22.05 kHz, and rings at 21.02 kHz above −100 dB for 160 ms before the peak; sinc-Ll
   is centred just below 22.05 kHz, is −13 dB at Nyquist, and rings above −100 dB for 410 ms. Any such sinc puts −13.1 dB
   of its energy before the main lobe. sinc-Mx is "apodizing" by attenuation, and the longest-ringing kind by time.
   [`ringing-and-gibbs.md` §7-8]
4. **The other time-domain defect is inside the passband: ripple is a pair of echoes.** Ripple δ·cos(2πfτ) puts
   broadband copies of every transient at ±τ, each δ/2 (one copy of δ after it if minimum phase): ±0.005 dB, the
   sharp preset of current AKM chips, allows echoes up to −71 dB, ~0.3-1.3 ms early. Computed: Purifi's 225-tap equiripple
   example gives −66.0 dB at ±1.24 ms; a 601-tap Kaiser-windowed sinc −114 dB, a 32,767-tap one −185 dB.
   One chip's apodizing preset measured 28 dB worse than its sharp preset on this test (Purifi). [`passband-ripple-echoes.md` §1-5, §3a]
5. **Minimum phase is not shorter, and its construction matters.** The minimum-phase version of a length-N FIR is
   length N; the "tail beyond N" is cepstral aliasing (−22 dB at 4×N to −92 dB at 4112×N), so the FFT must be ≥ 256×N, or 64×N after lifting |H|² by a
   tiny constant (exact length kept, ≤ 3 dB of stopband).
   Root finding fails from ~255 taps; designing via |H|² gives ~0.8× the length but hits a numerical wall at
   ~150 dB. At 44.1k a sharp minimum-phase filter delays 20 kHz by 180-520 µs more than LF; at 96k by 7 µs; intermediate
   phase scales that by (1−p): SoX `-I` is p = 0.5; HQPlayer's `-ip` was measured to keep about 80 % of the pre-ring.
   A third way, linear phase *in the passband only*, halves the pre-ring for a few µs of dispersion. [`phase-and-minimum-phase.md` §3-7]
6. **Apodizing (Craven 2003 and 2004, both read in full; at 44.1k foreshadowed by Pacific Microsonics' 1999 patent) is a system property**: one filter in the chain, gentler than the rest and
   already at zero where their transitions *begin*, makes the chain ring like itself. The papers offer it for 88.2k and up only, and claim no audibility.
   At 44.1k that means zero from about 20 kHz, which costs 14 dB at 18 kHz (or 24 dB at 15 kHz with Craven's own 96k filter);
   no chip preset does it, and HQPlayer's ext2-hires filters only by a steep cut (−3 dB measured at 18.35 kHz). At 88.2k+ a 20-40 kHz apodizer shortens a chain's ring 0.44 → 0.18 ms at
   no in-band cost; at 44.1k it is a trade: a 20-22.05 kHz apodizer *lengthens* the ring of a half-band-ADC recording
   (0.76-1.09 → 1.68-1.77 ms) and helps only sharp-edged ones (5.4 → 1.8); starting at 18.4 kHz helps those more (0.9 ms), does nothing for the
   half-band one, and costs 3.6 dB at 20 kHz.
   [`apodizing.md` §1a, §2-4, §8]
7. **Intermediate phase gives up some symmetry for less pre-ringing:** p = 0.25 (SoX `-p 12.5`) gives most of the pre-ring reduction.
   [`phase-and-minimum-phase.md` §6]
8. **Slow, short and NOS filters buy a short ring with images:** 24-25 kHz images 8-22 dB below a 19-20 kHz tone
   (NOS 1.6-2.4 dB); computed, through a mildly nonlinear stage NOS images create new in-band IMD at −72 dBFS (slow −86, sharp
   < −170), and none of them removes the recording's own ring. [`slow-short-and-nos.md` §2-4]
9. **"Time-frequency optimal" has three exact meanings with three winners:** the Gaussian (minimum RMS
   duration·bandwidth, product 1/4π; cannot be a brick wall: −3 dB at 20 kHz is −100 dB only at 115 kHz; dCS's
   Filter 5 is consistent with it), the prolate/DPSS (maximum energy in band; Kaiser within 2-4 dB), and the erf transition
   (Gaussian-windowed sinc: shortest ring for a given edge, at 1.5-1.8× the taps of Kaiser; this is what
   the published description of HQPlayer's gauss filters points to).
   [`gaussian-and-time-frequency-optimal.md` §1-4]
10. **Menus name little:** on DAC chips "apodizing" means only "full attenuation at fs/2" (HQPlayer also
   wants a corner ~1 kHz lower), "short delay" means not linear phase, "slow" means −6 dB or less at fs/2; and every fixed
    44.1k design sits on one trade line, ring above −100 dB × transition width ≈ 6-8 for a 120 dB filter (short ring ⇔ droop or leakage; no droop and no leakage ⇔ long ring). At 705.6/768k most
    chip menus no longer apply. [`dac-chip-filter-menus.md` §3-4; [`commercial-filter-philosophies.md`](commercial-filter-philosophies.md) §10; [`apodizing.md`](apodizing.md) §7]

## Settled / contested / open

**Settled (theory and measurement agree):**
- H = H_min·H_ap; minimum phase = minimum energy delay; the cepstral construction and its aliasing error (Oppenheim &
  Schafer; Damera-Venkata, Evans & McCaslin 2000).
- Ring frequency, envelope and duration follow the transition band; Gibbs overshoot ≈ 8.95 % is length-independent.
- Linear systems ring only with excitation at the band edge; recordings contain their ADC's filtering.
- Apodizing works at 88.2k+; NOS/slow filters leave images; a Gaussian magnitude cannot be sharp.
- In a multistage upsampler only the first stage sets the audio-band time response; later ×2 stages (to 705.6k or
  DSD) ring for 3-96 µs at frequencies the first stage has emptied (computed, [`decision-framework.md`](decision-framework.md) §2).

**Contested:**
- Whether pre-ringing is worse than post-ringing (minimum vs linear phase) at levels and frequencies music excites:
  vendor claims both ways, no controlled result in the sources read here (topic 05).
- Whether a 44.1k apodizer improves real recordings: Meridian and ESS say yes; Craven's 2004 paper does not claim it;
  computed here, it depends on the recording's ADC (§6 above) and rarely helps; dCS: "little to be gained" from long filters on recordings made by short ones.
- Whether "time smear"/"temporal blur" measures anything beyond the ring of the band edge (MQA, Ayre vs Atkinson,
  Laako): topic 05 and topic 12.
- What a long "mostly-sinc" window buys: Watts (Chord) prefers his WTA window to Kaiser by listening; computed, keeping
  coefficients close to sinc means keeping the 1/t ring for most of the kernel (−100 dB pre-ring ~500-690 ms against
  ~190-240 ms for Kaiser). [`commercial-filter-philosophies.md` §8]
- Designers' informal blind tests point in different directions: Putzeys (Purifi) found an ultrasharp filter obvious,
  a 0.45 fs half-band barely audible and minimum phase "highly audible"; Howard/Atkinson (2006) heard only a maximum-
  phase filter with confidence. No published protocol (topic 05). What other
  listeners chose, with counts: [listeners and filters](../05-psychoacoustics-audibility/listeners-and-filters.md).
- Whether image IMD from leaky filters matters with real music and real amplifiers (Harley's Wadia X-32 remark vs
  Ayre/MQA designers).

**Open:**
- Whether the census (one library, 164 tracks) holds for other libraries and by year of release.
- Whether a recording's ADC transition can be fingerprinted reliably from the file (Experiment B), enabling matched
  apodizing or deconvolution (computed: 1-2.4 ms gain, fragile to a 100 Hz-low edge estimate).
- The audibility threshold of filter echo pairs at −60 to −120 dB, 0.3-1.5 ms (asked for by Dunn 1998 and Purifi
  2026; untested).
- A band-limited all-pass that delays pre-responses above 21 kHz only, leaving the audio band untouched.

## What this means for our chain (ranked)

1. **Describe our filters by transition, phase and stopband, not by taps**, and report the metric set of
   [`decision-framework.md`](decision-framework.md) §4 item 7 for each: ring above −60/−100 dB on both sides, step overshoot, gain at 20 kHz,
   25 kHz image of 19.1 kHz, in-band group delay at 15/19/20 kHz. sinc-Mx should be described as "apodizing at
   21.02 kHz, long ring at 21.02 kHz", sinc-Ll as "Nyquist, longest ring at 22.05 kHz, exact to 22.05 kHz".
2. **Run Experiment B** (fingerprint a recording's own edge from transient pre-tails): a script, no listening; it enables item 4 for the
   30 % of tracks that have a sharp edge. Experiment A is done: the band edge is excited in most real tracks. Experiment C
   (how high the ring stands in music) is open. [`decision-framework.md` §5; [`ringing-and-gibbs.md`](ringing-and-gibbs.md) §6]
3. **For 88.2k+ sources add an apodizer** beside sinc-Ll: Craven's own coefficients (at 96k his 33-tap numerical filter is the best balanced, 31 taps near-minimum-phase and 19 symmetric are the alternatives; 15-17 at 192k) ring a fifth
   as long as no apodizer, or less, for 0.04-0.14 dB at 20 kHz; one per chain, switchable; state that it removes content above 20-40 kHz. [`apodizing.md` §8]
4. **For 44.1k, an early apodizer and a matched apodizer** (edge just below the recording's measured transition,
   width no narrower than the recording's; skip exact deconvolution unless the edge is known to ±20 Hz).
   [`apodizing.md` §9 D; [`decision-framework.md`](decision-framework.md) §4]
5. **Minimum- and intermediate-phase variants built offline** by the |H| cepstral route with FFT ≥ 256×N (64×N with the lift) and verified;
   intermediate p = 0.25 (SoX `-p 12.5`) or a passband-linear low-delay design (§6a) as the pre-response reducer.
   [`phase-and-minimum-phase.md` §8]
6. **For the NOS/R-2R DAC, keep full software reconstruction to 705.6/768k**; never offer a leaky "slow" filter as the
   only reconstruction at 44.1k; if a slow option exists, label it leaky or drooping. [`slow-short-and-nos.md` §7]
7. **Add the paired-echo probe to the filter checks**: a pulse with exactly nothing above its edge ([`scripts/echo_levels.py`](scripts/echo_levels.py)) through every filter
   and variant, target below −140 dB (passband ripple ≤ 10⁻⁶ dB); it catches equiripple designs and badly converted
   minimum-phase variants. [`passband-ripple-echoes.md` §3a, §6-7]
8. **A Gaussian-windowed long sinc** as an experiment (G): same edge as sinc-Mx, clean tail.
   [`gaussian-and-time-frequency-optimal.md` §7]

## The deep docs

| Doc | What is in it | Read it if |
|---|---|---|
| [`phase-and-minimum-phase.md`](phase-and-minimum-phase.md) | definitions, group delay of a zero, Hilbert/cepstrum and FFT-size bound, every min-phase method compared on one target, \|H\| vs \|H\|², intermediate phase, low-delay design, group-delay tables | you build or verify a phase variant |
| [`ringing-and-gibbs.md`](ringing-and-gibbs.md) | product theorem, envelope laws, beating, Gibbs history and overshoot table, the classical cures, signal dependence, the library census, sinc-Mx and sinc-Ll as measured, and how big such a ring is in real music | you need to say how long and at what frequency a filter rings, and when |
| [`passband-ripple-echoes.md`](passband-ripple-echoes.md) | Wheeler's paired echoes, Lagadec-Stockham, Dunn 1998, Purifi 2026, probe measurements of real filter types, chip ripple → echo bounds | you check a filter's in-band time behaviour |
| [`apodizing.md`](apodizing.md) | Craven 2004 in full (rule, filters, limits), the system argument, by-rate rules, what real tracks lose, 8 reconstructions × 3 recordings computed, Meridian, menu meanings, 96k and B-splines, experiments D-F | you decide whether and how to apodize |
| [`slow-short-and-nos.md`](slow-short-and-nos.md) | ZOH exactly, the slow filters on the market, images and downstream IMD computed, what slow filters really improve, the arguments by evidence class, spline interpolators | you are asked for a "slow" or NOS option |
| [`gaussian-and-time-frequency-optimal.md`](gaussian-and-time-frequency-optimal.md) | uncertainty principle, Gaussian limits, dCS F5 check, prolate/DPSS vs Kaiser vs Gaussian, Gaussian-windowed sinc cost, HQPlayer gauss, Bessel | you see "optimal time-frequency" on a filter |
| [`commercial-filter-philosophies.md`](commercial-filter-philosophies.md) | Meridian, Ayre, Wadia, Pacific Microsonics/HDCD, dCS, MQA renderers, Chord (WTA, computed model), Meitner IDAT, Purifi, HQPlayer: claims vs measurements | you compare with a commercial product |
| [`dac-chip-filter-menus.md`](dac-chip-filter-menus.md) | AKM, TI, Cirrus, Wolfson, ESS filter tables in Hz and µs, label → meaning map, what remains at 705.6k | you need to know what a DAC does with our stream |
| [`decision-framework.md`](decision-framework.md) | three knobs, decision procedure by source, errors to avoid, the research front (matched apodizing, deconvolution, phase linearising) computed, experiments A-H | you plan the filter set or the next experiments |

[`sources.md`](sources.md) lists every source with what it gave; [still to read](../still-to-read.md) what could not be reached; [`examination.md`](examination.md) what a second check found and changed; `scripts/` the 23
scripts behind every "computed here" number (outputs in `*.out`).
The [engineering page on windowed sincs](../../engineering/windowed-sinc.md) and the [engineering page on polynomials and NOS](../../engineering/apodizing-polynomial-and-nos.md) hold the min-phase recipe, SoX `-p` and the ZOH/image tables that this topic extends.
