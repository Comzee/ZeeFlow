# Graphic EQ and linear-phase EQ

Summary. A graphic EQ made of plain bells misses its own sliders by 4-9 dB, because neighbouring bands overlap. Solving for the
gains instead of copying the sliders brings that under 1 dB with the same filters, and the cost is one small matrix solve per
slider move. At 705.6k the best-known design needs none of its published treble adjustments. Linear-phase EQ keeps the
waveform's timing between frequencies and pays with sound before the event: for a 50 Hz Q 4 boost, more than 100 ms of it. It also costs
half its length in delay. For tone control and headphone or room correction in the bass, minimum phase is the right default; linear phase earns
its place only for broad, gentle corrections at middle and high frequencies, where neither choice is likely to be heard.

Evidence classes (a)-(f) as in the topic [README](README.md). Script: `scripts/graphic_eq_design.py` (+ `.out`).
Contents: §1 graphic EQ · §2 linear-phase graphic EQ · §3 length and resolution · §4 pre-ringing and what is audible · §5 which to choose · §6 for a player

## 1. Graphic EQ that does what the sliders say

**The problem** (a): in a cascade the dB responses add, and a bell one octave away still contributes. Copying slider values into bells overshoots
when neighbours agree and falls short when they alternate.

**The solution.** Aalto's "accurate" design [valimaki-2019, restating Välimäki and Liski 2017] (a, b):
- one peak filter per band whose gain at the neighbours' centres is a fixed share c of its own dB gain (c = 0.3 for octave, 0.4 for third-octave);
- with that shape the dB response is nearly proportional to the dB gain, so the bands form a matrix B of "dB at point k per dB of band j";
- solve B·g = target by least squares on the centres and the points midway, with B taken at a prototype gain of 17 dB;
- recompute B at the gains found and solve once more. One round brings the worst case under 1 dB, a second changes about 0.05 dB [liski-2017].

A review of the whole field is [valimaki-reiss-2016]. The target of ±1 dB is the field's own convention, usually justified by a just-noticeable difference of about 1 dB (c).

Recomputed here (e): 2,000 random settings within ±12 dB plus all-up and alternating; error at the slider frequencies.

| design | rate | median worst band | worst of all |
|---|---|---|---|
| octave, sliders copied into Q 1.41 bells | 705.6k | 4.8 dB | 6.5 dB |
| octave, matrix, no iteration | 705.6k | 0.56 | 0.88 |
| octave, matrix, one iteration | 705.6k | 0.39 | 0.64 |
| octave, matrix, one iteration, same bandwidths | 48k | 0.85 | 2.2 |
| third octave, sliders copied into Q 4.32 bells | 705.6k | 6.0 | 8.7 |
| third octave, matrix, no iteration | 705.6k | 1.1 | 3.3 |
| third octave, matrix, one iteration | 705.6k | 0.49 | 0.97 |

- The published "under 1 dB" holds. For third-octave bands the iteration is what does it.
- The 48k octave row fails because the top bands are squeezed against half the sample rate. The published design adjusts those
  bandwidths by hand, and a 2020 design prescribes the filters' gain at half the sample rate, reaching 0.81 dB for third-octave [ramo-2020] (b).
  **At 705.6k the plain formula is enough**; the special filters solve a problem an upsampling player does not have.

**Other routes.**
- *Parallel form:* all bands side by side; poles fixed, gains by least squares, 0.00-0.75 dB maximum error reported [ramo-2014] (b, abstract). A cascade can
  be converted to a parallel form with a delay [liski-2019] (abstract). The gain is parallel hardware, not sound.
- *A small neural network* in place of the solve: 99.6 % fewer operations, under 0.1 dB added error [valimaki-2019] (b). A 10×10 solve is
  microseconds on a computer, so there is nothing to win here (f).
- *Shelves only:* a cascade of shelving filters covers over 60 dB of range and is smoother than bells, which are limited to about 24 dB [schlecht-2025] (b, abstract).
  Relevant if a graphic EQ is used as a tone-shaping curve and not a repair tool.

All of these are minimum phase, since they are products (or exact rearrangements) of minimum-phase sections (a).

## 2. Linear-phase graphic EQ

A direct FIR needs several thousand taps at 48k to reach the lowest octave [bruschi-2022]. Bruschi et al. use one short half-band filter (19 taps, 11 non-zero)
stretched by powers of two, so each octave is cut from the previous: 109 multiplications per sample, under 1 dB maximum error over 1,024 patterns
of ±12 dB, and the sliders can be used directly without a matrix because the bands hardly overlap (b). The delay is 4,599 samples, **96 ms** at 48k.
Their low-latency version makes the bottom bands minimum phase and halves the delay to 48 ms, "quasi-linear-phase" above about 100 Hz [bruschi-2022b] (b).
That split, IIR bass and linear-phase rest, is also the sensible one for the ear (§4).

## 3. Length against low-frequency resolution (a, e)

The length **in seconds** sets what an FIR can do; the sample rate only sets how many taps that is. Worst error of one bell, Kaiser-windowed (dB):

| bell | phase | 50 ms | 100 ms | 200 ms | 400 ms |
|---|---|---|---|---|---|
| 105 Hz Q 0.7 +6 dB (a headphone bass shelf's scale) | linear / minimum | 0.2 / 0.1 | 0.05 / 0.02 | 0.01 / 0 | 0 / 0 |
| 30 Hz Q 1.4 +6 dB | linear / minimum | 2.3 / 1.4 | 1.2 / 0.5 | 0.4 / 0.2 | 0.1 / 0 |
| 50 Hz Q 4 −9 dB (a room mode) | linear / minimum | 5.5 / 2.7 | 3.5 / 1.0 | 1.6 / 0.3 | 0.5 / 0.1 |

- Minimum phase needs about half the length for the same error, because linear phase spends half its length before the event.
- 200 ms is 8,820 taps at 44.1k and 141,120 at 705.6k. Hence the split already recommended: FIR correction at the source rate, IIR at the output rate
  (`convolution-and-correction.md` §6). Partitioned convolution removes the delay of *computing*, not the half-length delay of linear phase
  (`../10-numerics-realtime-implementation/`).
- AutoEq's FIR export defaults to a 10 Hz grid, i.e. 100 ms: fine for headphones, too short for a narrow room mode.

## 4. Pre-ringing: how long, and is it heard?

A tone burst that starts abruptly at the bell's own frequency, through a linear-phase bell: how early the output rises above −40 and −60 dB (e).

| bell | above −40 dB | above −60 dB |
|---|---|---|
| 50 Hz Q 4 +6 dB | 117 ms before | 197 ms |
| 50 Hz Q 4 −6 dB | 67 | 127 |
| 50 Hz Q 1 +6 dB | 29 | 50 |
| 200 Hz Q 4 +6 dB | 29 | 49 |
| 1 kHz Q 10 +6 dB | 15 | 25 |
| 1 kHz Q 1 +6 dB | 1.4 | 2.4 |

It scales as Q/f₀ (the decay's time constant is about Q/(πf₀), 25 ms at 50 Hz and Q 4), and a boost rings longer than a cut of the same Q because the boost narrows the poles (a). The worst signal was chosen on purpose; music starts less abruptly.

What is known about hearing it:
- **Group delay, 500 Hz-4 kHz, headphones, ABX** [liski-2021] (b): thresholds for a local delay bump are −0.56/+0.64 ms on a pink impulse, the most revealing signal;
  on castanets and hi-hat −1.0 to −2.3 and +1.5 to +4.5 ms. Sound arriving *early* is slightly easier to hear than late, most of all below 1 kHz.
- **Loudspeaker responses played forwards and time-reversed** [liski-2018] (b): under 1 ms of group delay between 300 Hz and 1 kHz was not heard; bass emphasis made variation easier to hear.
- **Below 300 Hz**, where the table is worst, no controlled test was found. Backward masking is strong only in the last 1-2 ms and falls fast
  (`../05-psychoacoustics-audibility/temporal-resolution-and-masking.md`), so tens of milliseconds of ring before a bass note are not covered by it (a, f).
- Forum and vendor opinion is that linear-phase EQ dulls transients in the bass and is harmless elsewhere (c, d). It fits the above but is not evidence.
- For the ringing of sharp filters *at the band edge*, a different case, see `../05-psychoacoustics-audibility/filter-phase-and-ringing-audibility.md`.

So a 1 kHz Q 1 bell sits around the threshold, and a narrow bass filter is far above any threshold measured at higher frequencies.

## 5. Which to choose

| use | choice | why |
|---|---|---|
| tone control, headphone EQ | minimum phase (biquads) | no delay, no pre-ring; headphone resonances are mostly minimum phase, so the correction undoes their phase as well (a) |
| bass room modes | minimum phase | a mode is itself close to minimum phase; a linear-phase notch adds ring before the note |
| broad treble or mid tilt, Q ≤ 1 above 1 kHz | either | pre-ring of about 1 ms; probably inaudible |
| undoing a crossover's phase, matching two speakers | FIR of chosen phase | needs measured excess phase; `convolution-and-correction.md` §2 |
| blending an equalised with an unequalised copy | linear phase | in-phase sum; a studio case, not a player's |

- **Peaks:** linear-phase EQ adds no phase rotation, so it does not raise peaks beyond its gain; minimum-phase bass filters can (`intersample-peaks-theory.md` §6.3).
- **Mixed phase:** minimum phase below a chosen frequency, linear above, or a cap on the pre-ring time as HQPlayer 6.3 added
  (dsp-09 `hqplayer-modulators-shapers-and-pipeline.md` §9) (c). No listening test comparing them was found.

## 6. What this means for a player at 705.6/768 kHz

1. **Offer parametric EQ in biquads at the output rate as the default** (`iir-eq-design-and-numerics.md`). It needs neither FIR length nor latency.
2. **If a graphic EQ is offered, solve for the gains.** Octave: bandwidth 1.5·f₀, c = 0.3. Third octave: 0.466·f₀, c = 0.4. One iteration, double precision, no treble fix-ups. Test: 2,000
   random settings, worst error under 1 dB at the sliders. Take headroom from the resulting curve, not from the largest slider.
3. **Linear-phase EQ as an option belongs before the upsampler**, folded into the convolver, with the delay shown to the user. Warn, or fall back to minimum phase, when Q/f₀ exceeds about 5 ms
   (Q 1 at 200 Hz) (f).
4. Never run a linear-phase bass filter at 705.6k: 141,000 taps for what a 5-multiply biquad does better.
5. Gain moves by the user need the smoothing of [dynamic-eq.md](dynamic-eq.md) §2; for an FIR, cross-fade two filters.

Open: audibility of linear-phase EQ below 300 Hz on music at Q 1-4. A player that has both forms could settle it with an ABX switch.
