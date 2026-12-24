# The million-tap class: Chord's WTA, PGGB, HQPlayer, and what more taps can and cannot deliver

**Summary.** A filter flat to f_p and zero on the images reconstructs any signal band-limited to f_p *exactly* like the
ideal sinc, whatever its impulse response looks like (§2); "keeping coefficients equal to sinc" optimises the L2 error
of full-band content, which the plain truncated sinc already minimises (§3). Length buys accuracy only in the last few
Hz below Nyquist: for white full-band content the rms error falls 3 dB per doubling and is still −50 dB at a million
taps (§4). Watts' published WTA figures (12 Hz to −100 dB at 1M taps, half the coefficients equal to sinc) are compatible with each other:
a computed bound allows a flat centre of up to about three quarters (§3); PGGB in 2026
reversed its long-filter position and now sizes filters to arithmetic precision below 20 kHz; Chord's 2026 Quartet
goes to 4M taps in a multi-stage "Blackbird" structure; a public 16k-vs-4M null test differs only above the cutoff (§1, §6).

## Contents
1. The players and what they have published
2. The theorem: impulse-response likeness to sinc is irrelevant below the passband edge
3. L2 versus L∞: what "coefficients equal to sinc" optimises, and Watts' figures reproduced
4. Diminishing returns, quantified
5. The cost: ringing length and latency
6. What the length cannot deliver
7. Settled, contested, open

---

## 1. The players

**Chord Electronics (Rob Watts, WTA).** The M Scaler (2018) has "1,015,808" taps at 16× (705.6/768k), Dave "only
164,000"; FPGA (Xilinx XC7A200T, 528 of 740 DSP cores), "56-bit resolution in the calculations", latency ~0.6 s at
705.6k, a 0.1-s "asymmetric" filter for video [chord-mscaler-2018, read]. The WTA ("Watts Time Alignment") window
"is a closely guarded secret" [same]. Watts' own description (Head-Fi, 2020-11-11): the WTA is
"a unique windowing function designed to maximise the accuracy of recovering transient timing", a compromise between
"ensuring as much of the coefficients are sinc" and avoiding "a rapid change in coefficients going from zero … up to
full sinc"; the equation "has 5 variables - the first being tap length", one of which "has to be set to 10 parts per
million accuracy", tuned by "thousands of listening tests". His measured transitions at 1M taps, "corner to −100 dB",
noise stimulus: rectangular "some 6kHz", WTA "some 12Hz", Kaiser "only 3Hz" [watts-2020-wta, read]. His listening
notes rank WTA above Kaiser above rectangular at equal length and claim no convergence at 1M taps [same]: these are
designer claims (category c) from uncontrolled listening (category d). GoldenSound measured the M Scaler's digital
output (white noise in at 44.1k, 176.4k out, 32k-point FFT, > 50 averages): "over 100dB attenuation in less than
15hz"; a single-sample impulse is detected and answered with a zero-order hold ("anti-testing measures"), so the
response had to be derived from noise; the dither is Gaussian at the lower rates (floor ≈ 130 dB below the noise stimulus; the article's
update, an earlier version here said TPDF), with noise shaping at 16×; latency 719 ms; all output is lowered by 2.781 dB [goldensound-mscaler-2022, read in full; category b]. A forum
user's reconstruction from those plots describes the window as "a convolution of a rectangular window with cosine
tapers", i.e. a Tukey-like taper [same, reporting a SuperBestAudioFriends post, secondary]. That description does not fit Watts' own
12 Hz: every Tukey window short of a full Hann is 23 Hz wide or more at −100 dB (§3, computed here).

Chord's 2026 successor, Quartet (five Xilinx 200T FPGAs, "3,700" DSP cores), runs 4M taps of a new "Blackbird WTA"
with 3 s of latency [watts-headfi-quartet-2026, read in part; category c]. Watts' launch post says the old WTA's five
variables were balanced so finely because "the DAC interpolation filter has two ways of damaging transient timing,
and they were in opposition", and that with the old structure "we would need impossibly long interpolation filters";
Blackbird "uses multiple stages of parallel filtering" ("four filter stages") that treat the two separately, claims
"at least a ten fold improvement in transient timing accuracy over the original WTA for the same tap length", and
gives two implementation facts: coefficients "optimised and calculated to 64 digits accuracy, then aggressively noise
shaped", and "direct implementation, not through transient damaging FFT convolution" [same]. The two "ways" are not
named there. **An October 2026 interview says more** [watts-soundnews-2026, read in part; category c]. "There are two things
degrading transient timing, and they're contrary to one another. You improve one, you make the other one worse"; with a
single-stage filter, driving both below his threshold would take "four times 10 to the 28" taps, a delay of "900 trillion
years"; in Blackbird "the sinc function aspect immediately gets ten times better" and "the other problem I can completely
eliminate with the new filter structure", after which the length still wanted is "tens of seconds". The arithmetic is
consistent (4·10^28 taps at 705.6 kHz is 1.8·10^15 years, half of which is the delay). And the two opposed errors have
natural names in filter theory: how close the coefficients stay to the sinc's, which is the *L2* error of full-band content
(§3), and how smoothly the window ends, which sets the *peak* error far from the edge. §3 shows that they do trade against each
other in any single window, and §4 that the first falls only 3 dB per doubling, so that any demanding threshold on it leads to
astronomical lengths: at 4·10^28 taps the rms error of white full-band content would be about −280 dB (own reading,
category e; Watts does not define either error or give the threshold). That is a true property of the criterion, not evidence
that the ear applies it.

On the FFT claim: an FFT convolution is mathematically identical to the direct sum and
differs from it only by rounding, which grows as O(ε·log N) (about 10^−15 relative in double; the 2^24-point FFT of
a million-tap kernel here agreed with exact sums to its −300 dB floor, `design-numerics.md` §5); run-time numerics
are topic 10's subject (`../10-numerics-realtime-implementation/`). A rationale offered by an owner on Head-Fi, that overlap-add
or overlap-save forces a window onto the taps "back to square one" [headfi-quartet-disc-p114; category d], does not
hold: both compute the exact linear convolution with the unmodified taps (blocks are zero-padded, not windowed),
so the only difference from a direct sum is rounding. The 64-digit design matches this topic's finding that
double precision stops near 185 dB for an optimised design (`optimal-design-methods.md` §3.4); noise-shaping the
coefficient quantisation is the FPGA counterpart of the coefficient-precision question of `design-numerics.md`.

In a 2018 talk on the M Scaler Watts gives two more specifics (auto-captions, garbled in places): the WTA is "extremely
close to an ideal sinc function filter … half the coefficients are identical to an ideal sinc function"
[watts-nintronics-2018, 00:08:30–00:08:50]; and the reason for a million taps is that the sinc's coefficients "decay
below 16 bits … when you hit about three quarters of a million taps", the M Scaler's being "sixteen point seven bits"
[00:13:00–00:13:50] (category c). The second is exact arithmetic (computed here): at 16× the sinc envelope after n input
samples is 1/(πn); it falls below 2^−16 at n = 2^16/π = 20,861, a span of 2·20,861·16 = 667,600 taps, and at 2^20 taps
(n = 32,768) it is 9.7·10^−6 = 16.65 bits. It is a criterion on the *size of the last coefficient*, not on the
reconstruction error: a truncated sinc of that length has an rms error on full-band white content of −55 dB, and of
zero on content below 20 kHz once any window is applied (§2, §3). The first specific is compatible with his 2020 transition figure (§3).
**Corrected:** this file used to say that the two could hardly be reconciled, because no taper tried with a flat central half came below 19 Hz.
That was a statement about the tapers tried, not a limit.

In a 2026 interview Watts adds: going from half a million to one million taps (2017) gave "a profound change in depth
performance" [watts-2026-interview, 01:24:57]; a listening test of a deliberate small-signal delay was, he says,
"accurate within a couple of nanoseconds" at "minus 301 dB" and audible as depth [01:30:00–01:31:00]; and his current
filter "rings for 3 seconds because it's looking at six seconds worth of music" [01:52:25], which he defends with the
correct observation that a *band-limited* impulse produces no ringing in a long filter but does in a short one
[01:51:50–01:52:45] — the theorem of §2 below, read from the other side (claims of category c, apart from that last
point, which is established theory).

The argument behind the length, as Keith Howard put it in the same 2018 article: the sinc envelope decays as 1/(πn);
for it to fall 100 dB requires n = 31,831 samples each side, 1.443 s at 44.1k, "pretty close to the filter length
provided by Chord's M Scaler" [chord-mscaler-2018]. §2 shows why the *envelope of the sinc* is not the quantity that
sets the reconstruction error.

**PGGB (Remastero).** Offline (and since 2025 "Live") whole-track upsampler. 2025: an article comparing PGGB (then
FFT-based, whole-track, at 64–256-bit precision) with a 4065-tap ACG-windowed apodizing filter, a "2M Flat-top
Windowed Sinc … HFT248D" non-apodizing filter and a "250k Optimized Windowed Sinc" with a "proprietary optimized
window", on a periodic band-limited 44-Hz sawtooth whose harmonics stop "just short of" 22.05 kHz
[remastero-2025, read]. 2026-09-13: "Is it possible to achieve perfect upsampling?" introduces a new "Precision
Optimized Upsampling Engine" and reverses the long-filter position [remastero-2026, read; remastero-2026-meas, read]:

- worst-case reconstruction accuracy, 260k taps, 16×: rectangular 12/7 bits, Kaiser β = 10.35 24/19 bits, Tukey
  α = 0.5 28/13 bits, their window 207/8 bits (DC–20 kHz / 20–22 kHz);
- holding their taper fixed and adding flat sinc coefficients, 1M → 2M → 4M taps: 403 → 404 → 405 bits below 20 kHz,
  28 → 29 → 30 bits in 20–22 kHz, "approximately one extra bit per doubling";
- compact filters sized to precision below 20 kHz: ~50k taps for 107 bits, ~60k for 128 bits, ~200k for 256 bits;
- listening (their own and testers', uncontrolled): after low-pass filtering the 20–22 kHz region, "the sound no
  longer changed with filter length or window parameters, provided reconstruction error in the retained band remained
  below the numerical error level of the processing", and the low-pass itself was heard as "a significant
  improvement" (category c/d).

Their accuracy figures were computed in MATLAB with Advanpix at 386–1024 bits [remastero-2026-meas]. The window law
of this topic reproduces their three published conventional-window rows to within 0.5–1.4 bits (`window-method.md`
§1), which makes both their measurement method and the law credible.

**HQPlayer (Signalyst).** sinc-M/Mx (1M taps at 16×, apodizing, ~240 dB), sinc-L/Ll (non-apodizing, "extreme"
steepness, ~120 dB), closed-form-M/16M (2× only) [[prior art](../../prior-art/README.md)]. Laako: "number of taps is pretty pointless figure to
evaluate filters", and the "more interesting challenge is to make the filter as short as possible in time domain while
being as good as possible in frequency domain" [[prior art](../../prior-art/README.md)]. Analysed in `hqplayer-filters-analysed.md`.

So by 2026 the three best-known long-filter vendors split: Chord still argues for length and window; PGGB now argues
for precision below 20 kHz plus a separate treatment of 20–22 kHz (in effect an apodizing cut, which the manual also
ascribes to sinc-Mx); Signalyst ships both kinds and does not judge filters by tap count.

## 2. The theorem

Let x be band-limited to |f| ≤ f_p < f_in/2 (its spectrum is zero above f_p). Upsampling by L inserts zeros, giving a
spectrum X(f) repeated at multiples of f_in. Filter it by H. The output spectrum is H(f)·Σ_m X(f − m f_in). If H(f) = 1
for |f| ≤ f_p and H(f) = 0 for |f − m f_in| ≤ f_p, m ≠ 0, then the output spectrum equals X(f) on the baseband and is
zero elsewhere, exactly what the ideal sinc (H = brick wall at f_in/2) produces. **So any two filters that are flat
on [0, f_p] and zero on the images give identical outputs for every such input, sample for sample**, regardless of
their lengths, windows or how much their impulse responses resemble sinc. With finite filters "flat" and "zero" hold to
δp and δs, so the outputs differ by at most (δp + δs)·Σ|spectrum| in the worst case, i.e. at the 10^−10 level for 200
dB designs (derivation; standard result restated; the numerical confirmation is a reconstruction table:
4.8k and 1M taps both at the −216 to −219 dB double-precision floor for tones below 20 kHz [[engineering page on very long filters](../../engineering/very-long-filters.md)]).

The corollary for transients: a transient is not special. A band-limited click, step or "leading edge" is a signal
like any other; its samples determine it, and a filter flat over its band reconstructs it exactly, including its
timing between samples. The time resolution of a band-limited system is not limited by the sample period (that is
topic 01's subject, `../01-sampling-theory/`). What differs between a 4.8k-tap and a 1M-tap filter is only how they
treat content between ~20 kHz and f_in/2, where the shorter filter has its transition.

So the honest form of the long-filter argument is: **"recordings contain content right up to f_in/2, and only a long
filter reconstructs content within a few Hz of f_in/2 correctly."** That is true; §4 prices it.

## 3. L2 versus L∞, and Watts' figures

**What "as many coefficients as possible equal to sinc" optimises.** By Parseval, the rectangular truncation of the
sinc is the length-N filter of least integrated squared error against the brick wall over the whole band
(`optimal-design-methods.md` §2.1). For a white input filling 0…f_in/2 the rms reconstruction error is exactly that
integrated error, so **the plain truncated sinc is the L2-optimal interpolator for white full-band content**, and
any window that keeps more coefficients near their sinc values moves toward that optimum. Computed here
(`scripts/out/ringing_returns.out`), κ = 2∫T(b)²db, the integrated squared error in bins:

| Window | κ (bins) | rms error, white full-band input, L = 16, N = 2^20 |
|---|---|---|
| rectangular (truncated sinc) | 0.103 | −55.0 dB |
| Tukey r = 0.5 | 0.128 | −54.1 dB |
| Lanczos | 0.156 | −53.2 dB |
| Hann | 0.184 | −52.5 dB |
| Kaiser β = 21.3 (200 dB) | 0.346 | −49.8 dB |
| Kaiser β = 28 (260 dB) | 0.396 | −49.2 dB |
| HFT248D | 0.612 | −47.3 dB |

*Which norm hears what.* There is a precise statement behind both preferences (Weisburn, Parks & Shenoy, as given by
[selesnick-lang-burrus1996 §2.2, read]): over all inputs of unit energy, the minimax filter minimises the worst-case *energy* of
the error signal, and the least-squares filter minimises the worst-case *pointwise* error in time. So "the reconstruction
between the samples is as accurate as possible at every instant, for any signal up to Nyquist" is a legitimate reading of the
truncated sinc's optimality, and Watts' instinct has a theorem under it. The two criteria part only for content inside the
transition band; for content below the passband edge both errors are bounded by δ (§2).

The spread is 8 dB in L2, against 150–250 dB in L∞ (the rectangle's peak error is −21 dB at any N; the Kaiser's is
−260 dB). So Watts' design criterion has a precise meaning: it trades peak error (image suppression, passband ripple
near the edge) for a few dB of rms error over the whole band, all of it in the last few Hz below the cutoff.

**Watts' published transitions, reproduced.** At 1,015,808 taps and 705.6k one bin is 0.695 Hz. He does not define "corner", so the distance to
−100 dB is given from three possible ones (`scripts/wta_bound.py`, `scripts/out/wta_bound.out`):

| Window | from −6 dB | from −3 dB | from −0.1 dB | Watts' figure |
|---|---|---|---|---|
| rectangular (envelope) | 7.0 kHz | | | "some 6kHz" |
| Kaiser, β = 10 / 12 / 14 | 2.3 / 2.6 / 2.9 Hz | 2.7 / 3.0 / 3.4 | 3.9 / 4.3 / 4.7 | "only 3Hz" |
| Hann | 11.9 Hz | 12.2 | 12.9 | WTA: "some 12Hz" |
| Tukey, r = 0.9 / 0.5 / 0.2 / 0.05 | 27.9 / 25.2 / 42.6 / 111.9 Hz | 28.2 / 25.4 / 42.8 / 112.0 | 29.7 / 27.5 / 46.6 / 117.7 | |

The rectangular and Kaiser figures are his to within his rounding, whichever corner is meant. A cosine-tapered flat-top is excluded.
**But a Hann window is not the only one that gives 12 Hz.** Fixing the central fraction f of the taps at exactly sinc and leaving every other window value free
between 0 and 1, linear programming gives the smallest −6 to −100 dB distance any window can have:

| Central fraction equal to sinc | 0 | 25 % | 40 % | 50 % | 60 % | 75 % |
|---|---|---|---|---|---|---|
| smallest distance to −100 dB | 2.1 Hz | 4.1 | 5.3 | 6.0 | 7.3 | 11.3 Hz |

(N = 403, cutoff f_s/4, in bins, scaled to 1,015,808 taps.) So "half the coefficients identical to an ideal sinc" and "some 12 Hz" are compatible, and the flat part
can be at most about three quarters. Topic 09 arrives at the same place from the other side: a fit to GoldenSound's measured edge gives a window
with about 60 % of its taps equal to sinc and a taper much smoother than a cosine, −100 dB about 12 Hz from the corner, flat part at most about 70 %
(`../09-hqplayer-and-commercial-upsamplers/chord-pggb-and-megatap-upsamplers.md` §2). **The two topics agree, and this file's earlier conclusion, that the WTA behaves like a Hann window tapering
over its whole length, is withdrawn**: it rested on the transition figure alone. The formula stays unknown, and his listening results cannot be checked.

What the choice costs, by the same table: at 1M taps a WTA-like window gives up about 9 Hz of transition against a Kaiser, for an L2 error a few dB lower (first table of this section).

**PGGB's Tukey-vs-Kaiser result** ("Tukey provides greater reconstruction accuracy through 20 kHz … Kaiser performs
better in the 20–22 kHz band" [remastero-2026]) depends on the Kaiser parameter: their β = 10.35 is tuned for ~100 dB
(D = 6.4), so at 2050 Hz from the cutoff it is limited by its own sidelobes (24 bits). A Kaiser with a larger β beats
the Tukey below 20 kHz by any margin wanted (D grows only linearly with A): by the law, β ≈ 140 at 260k taps gives
≈ 207 bits below 20 kHz with its transition within ~120 Hz of Nyquist, matching their own window's 207/8-bit result
(`window-method.md` §5, law extrapolated beyond double precision; inference that their window is in this class).
**No window beats a tuned Kaiser by more than a few per cent of length at a given band edge, and no linear-phase filter at
equal ripple by more than 6 dB** (`window-method.md` §4.2, `tap-count-laws.md` §2); the differences in their table are differences in where each window
puts its transition.

## 4. Diminishing returns, quantified

**Full-band white content.** For a Nyquist-cutoff windowed sinc, the error power relative to the signal power of a
white input filling 0…f_in/2 is e² = 2κL/N (derivation: the integrated squared response error, κ bins of f_s/N each,
over the f_in/2 = f_s/(2L) band, doubled for the image side). So **e falls 3 dB per doubling of N, independent of the
window, and N = 1,048,560 gives −47 to −55 dB.** Reaching the 24-bit level (−144 dB) for white full-band content would
need N ~ 10^15 taps (computed here; `scripts/out/ringing_returns.out` for κ). No FIR filter reconstructs white content right up
to Nyquist accurately; the error is confined to the last few Hz, and only its *width* shrinks.

**Peak error at a fixed distance below Nyquist.** If the taper is fixed in absolute length while flat sinc coefficients
are added (PGGB's experiment), the window near the cutoff behaves like a rectangle whose length grows, whose tail is
1/(π²b) with b ∝ N at a fixed distance in Hz: the error falls 6 dB (one bit) per doubling. PGGB measured
"approximately one extra bit per doubling", 13 dB over two doublings [remastero-2026-meas]: consistent (derivation).
If instead the whole window is scaled (Kaiser at fixed β), the error at a fixed distance in Hz falls much faster,
because that distance moves out along the window's tail in bins.

**Content as recorded.** For a source whose spectral density in the top band is X dB below its average density, the
white-content figures above improve by X dB. Most 44.1k content near 22 kHz is the recording's own anti-alias
transition, aliasing from half-band decimators (which reach their stopband only at ~24.1 kHz) and dither noise
(ADC-side filters are topic 12's subject). A filter that reconstructs that band "accurately" reconstructs those.

**What N buys, in one line**: the 20–22.05 kHz specification is met at 200 dB by ≈ 4.7k taps (292 per phase); every
further doubling halves the width of the band below Nyquist in which content is not reconstructed (9 Hz at 1M taps,
200 dB) and costs a doubling of arithmetic, latency and ringing duration.

## 5. The cost: ringing and latency

Pre-ringing extent at 705.6k, time before the peak during which |h| exceeds the level, computed here
(`scripts/out/ringing_returns.out`):

| Filter (1,048,559 taps) | −60 dB | −100 dB | −120 dB | −144 dB | −200 dB | −240 dB |
|---|---|---|---|---|---|---|
| Kaiser β = 28, fc 21,025 Hz | 7.5 ms | 220.2 ms | 343 ms | 449 ms | 610 ms | 680 ms |
| Kaiser β = 21.3, fc 21,025 Hz | 7.5 ms | 242.4 ms | 384 ms | 503 ms | 670 ms | 728 ms |

Sautium measured ±160.2 ms for sinc-Mx and ±409.8 ms for sinc-Ll at −100 dB [[prior art](../../prior-art/README.md)]. At −60 dB
both agree (7.5 ms): down to there the ringing is the sinc's own 1/t envelope at the cutoff frequency and the
window has not yet acted; length changes only how long the ringing lasts below about −80 dB. The ringing is a tone at
the cutoff frequency (21,025 Hz here), excited only by input content near that frequency (§2: content below the
passband edge is reproduced exactly, with no pre-ringing at all). Whether pre-ringing at −100 to −144 dB, at 21–22 kHz,
lasting 0.2–0.7 s, can be heard is topic 05's question (`../05-psychoacoustics-audibility/`); the [engineering page on windowed sincs](../../engineering/windowed-sinc.md)
found nothing that settles it [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)]. Latency is half the length: 0.743 s at 705.6k.

## 6. What the length cannot deliver

- **Nothing below the passband edge of a shorter filter.** By §2, a 4.7k-tap 200-dB filter and a million-tap one give
  the same output for content below 20 kHz to −216 dB [[engineering page on windowed sincs](../../engineering/windowed-sinc.md)].
- **Nothing the recording does not contain.** Content above the source's own ADC/SRC transition is absent or aliased;
  a long filter reconstructs the aliasing as faithfully as the music.
- **No timing information.** Timing between samples is carried by the in-band spectrum, already exact for any flat
  filter (§2).
- **Not convergence in L2.** The full-band rms error improves 3 dB per doubling forever (§4); "converging at 1M taps"
  in any measurable sense happens only for band-limited test content, and there it happened at ~5k taps.
- **Not depth.** The depth (200–260 dB) is set by the window, not the length; it is reached at every length.

The nearest public experiment is a null test, not a listening test: on Audio Science Review the author of DeltaWave
filtered a 2-minute 24/44.1k music file with a 16k-tap and a 4M-tap linear-phase lowpass, both cut at 21,150 Hz (the
4M one "drops the signal by nearly 300 dB within a 20 Hz transition band"), and subtracted the two: the difference was
−124.4 dBFS rms (−229 dBA), sharp transients peaked at −112 dB, the difference spectrum and spectrogram were empty
below the cutoff, and the phase difference was of order 10^−7 degrees; he heard nothing with 100 dB of gain
[asr-pkane-2022, read in part; category b, measured by a third party, at 1× rate rather than as an interpolator]. That
is the theorem of §2 seen in a real track: two filters that share the passband give the same output except for
the content inside the transition band where they differ. A reply in the thread makes this section's other point,
that the extra taps would be better spent on passband flatness than on narrowing an already deep transition
[asr-pkane-2022, post by "seashell"; category d].

What it can deliver: a transition a few Hz wide, so that content up to within a few Hz of f_in/2 is passed and images
from within a few Hz above f_in/2 are removed, at the cost of a proportional ringing length and latency. If the
recording has meaningful content in the last 0.1 % of its band and one wants it passed rather than cut, that is the
only way.

## 7. Settled, contested, open

- *Settled:* the theorem of §2; that Watts' three published WTA figures are mutually consistent (§3); the 3-dB-per-doubling law for full-band L2 error; that depth is a window property; that
  the rectangle is the L2 optimum and the worst L∞ choice; Watts' and PGGB's published transition and accuracy numbers
  are reproduced by the window law.
- *Contested:* that WTA or any window sounds different from a tuned Kaiser at equal length (claims only, no controlled
  test found; the one public 16k-vs-4M null test finds a −124 dBFS rms difference, all above the cutoff,
  [asr-pkane-2022]); that 20–22 kHz content or its treatment is audible (PGGB's 2026 listening report says the low-pass
  itself improved the sound, uncontrolled).
- *Open:* a controlled listening test of length (5k vs 1M taps at equal window and cutoff) with the 20–22.05 kHz band
  content varied independently; this is the single experiment that would settle the million-tap question
  (`candidates-and-open-questions.md` C5).
