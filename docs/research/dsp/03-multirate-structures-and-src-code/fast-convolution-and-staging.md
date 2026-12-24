# Applying long interpolation FIRs fast: direct, FFT, partitioned, one stage against a cascade

**Summary.** For a million-tap interpolation filter the choice of *how to apply it* changes the cost by three orders of
magnitude and the latency from milliseconds to seconds; the choice of *how many stages* changes it by a further
2–1000×. Computed here per channel (`scripts/cost_calc.py`, `cost_calc.out`): a 1,048,576-tap filter at 16× (705.6 kHz)
costs 92 GFLOP/s applied directly (131,072 flops per output at 16×; the cost per *second* is the same at every L,
because the taps used per output fall as the rate rises) but 0.15 GFLOP/s as one overlap-save FFT (2^21 points), and 0.08 GFLOP/s when the zero-stuffing is done
by spectral replication (libsoxr's trick); uniform partitioning trades that back for latency (16 partitions:
93 ms blocks at 0.21 GFLOP/s; 256 partitions: 5.8 ms at 1.5 GFLOP/s), and an optimal *non-uniform* partition takes most of that
back (5.8 ms at 0.46, 0.09 ms at 0.73 GFLOP/s, §3). Going to 256× (11.3 MHz, the PCM before a DSD
modulator) in one stage needs a 16.8 M-tap filter and a 2^25-point FFT (≈ 256 MiB of filter spectrum per channel
in double); a "-2s" plan (long filter to 8× or 16×, then a 200–430-tap stage) does it at about a quarter of the
flops and a sixteenth of the memory, which is what HQPlayer's manual says the -2s filters are for. These are
operation counts: topic 10 measured that they hold while the FFT fits in cache and are 3–5×
optimistic past it.

## Contents
1. What is already in the engineering notes
2. Direct polyphase against FFT overlap-save, at the output rate and by spectral replication
3. Partitioned convolution: latency against cost
4. One stage against a cascade
5. To DSD rates, and why "-2s" exists
6. Quality: what a cascade changes and what it does not
7. Latency and seeking
8. Beyond flops
9. Converting the whole signal with one FFT ("giant FFT")

---

## 1. What is already in the engineering notes

The [engineering page on FFT convolution](../../engineering/fft-convolution.md) covers Wefers' UPOLS cost formula and guideline, Gardner's zero-delay non-uniform partition,
García's optimal partition search, Wefers' NUPOLS clearance argument, FFT libraries (Ooura, FFTW, pocketfft) and the
FFT rounding-error table, plus Table 3.2 (direct polyphase cost at 705.6k). This doc adds the multirate dimension.

## 2. Direct against FFT

Cost model (stated, conventional; class (e)): a real FFT of size M costs 2.5·M·log2 M flops; a complex
multiply-accumulate per bin 8 flops; a real MAC 2 flops. Filter N taps at the output rate fs_out = L·fs_in.
- **Direct polyphase**: N/L MACs per output, i.e. N MACs per *input* sample whatever L is — so a fixed tap count costs
  the same per second at every output rate, and a fixed *time span* (taps ∝ fs_out) costs ∝ fs_out (92 GF/s at 16×,
  1,480 GF/s at 256×, §5).
- **Overlap-save at the output rate** on the zero-stuffed signal, block B = M − N + 1, M = 2^⌈log2 2N⌉:
  (2·rfft(M) + 8·M/2)/B per output ≈ 10·log2(M) + 8.
- **Spectral replication** (libsoxr's DFT stage, `code-soxr-and-sox-rate.md` §5): the zero-stuffed block's spectrum is
  the input block's spectrum repeated L times, so the forward FFT is done at the input rate (size M/L) and only the
  inverse is at size M: roughly halves the operation count (topic 10 measured 36 % less time, not 50 %, because the
  large inverse FFT, which is the slow one, stays). libDSP's `clFFTInterpolator` and BruteFIR fed zero-stuffed data do
  the full-size forward FFT instead.

Computed (`cost_calc.out` §1), N = 1,048,576 taps, per channel:

| L (fs_out) | Direct | OLS, block = N (latency of one block) | OLS + replication |
|---|---|---|---|
| 8 (352.8k) | 92.5 GF/s | 0.077 GF/s (2.97 s) | 0.044 GF/s |
| 16 (705.6k) | 92.5 | 0.154 (1.49 s) | 0.083 |
| 64 (2.82M) | 92.5 | 0.615 (0.37 s) | 0.32 |
| 256 (11.29M) | 92.5 | 2.46 (0.09 s) | 1.28 |

The FFT (plain OLS) is 1,200× cheaper at 8×, 600× at 16×, 150× at 64× and 38× at 256×: for a fixed tap count its
advantage shrinks as the output rate rises, since direct polyphase only touches N/L taps per output. For a fixed time
span the ratio keeps growing with the rate (980× at 256×, §5). This is why HQPlayer-class million-tap filters are only
practical as FFT convolution (or on a GPU). At the same time, a 1M-tap filter at 256× spans only 93 ms: the "length" that matters for the time
response is the span in seconds, not taps.

## 3. Partitioned convolution: latency against cost

Computed (`cost_calc.out` §2), N = 1,048,576 at 16×, uniform partitions of B = N/P, FFT 2B, frequency-domain delay line:

| P | Block B | Block latency | GF/s | with replication |
|---|---|---|---|---|
| 1 | 1,048,576 | 1486 ms | 0.154 | 0.083 |
| 16 | 65,536 | 92.9 ms | 0.210 | 0.153 |
| 64 | 16,384 | 23.2 ms | 0.467 | 0.417 |
| 256 | 4096 | 5.8 ms | 1.54 | 1.49 |
| 1024 | 1024 | 1.45 ms | 5.86 | 5.83 |
| 4096 | 256 | 0.36 ms | 23.3 | 23.2 |

In operation counts, up to ≈ 16 partitions cost little extra; on a real machine a few partitions are *faster* than none,
because the FFTs then fit in cache. Topic 10 measured this very filter in double precision on one core
(`../10-numerics-realtime-implementation/benchmarks-measured-here.md` §2): 29.5 ns per output unpartitioned, **21.6 ns with
4 partitions**, 34.5 with 16, 94 with 64, 347 with 256 (4× real time) and 1,362 with 1,024 (barely real time). (BruteFIR's documented advice is "more than about 16 partitions are
generally not recommended" [brutefir-doc].) Past that the 8·P complex MACs per bin dominate and cost grows linearly
in P. Note that for a *linear-phase* filter the block latency is dwarfed by the filter's own delay N/2 (0.74 s at
16× for 1M taps), so partitioning only matters for minimum-phase filters, for live input, and for the time to first
sound after a seek (§7).

**Non-uniform partitions: the best plan for each latency** (computed here, `scripts/nupols_cost.py`, `nupols_cost.out`, class
(e)). Small blocks at the start of the impulse response set the latency; large blocks later do the bulk cheaply. García
[garcia2002] (read in full) showed that a few block sizes, each used for many partitions through one frequency-domain delay line,
beat Gardner's steady doubling [gardner1995] by more than two, and found the optimum by dynamic programming. The same search is
written here and checked against his worked example: 131,072 taps, 256-sample latency, his cost model give 304
multiply-adds per output with 8 × 256, 7 × 2,048 and 7 × 16,384 blocks, exactly the published plan and cost.

For the 2^20-tap filter at 16×, GFLOP/s per channel with a plain forward FFT:

| First block (latency) | Uniform | Best, no scheduling slack | Best, each level one period to compute | That plan |
|---|---|---|---|---|
| 64 (0.09 ms) | 94.0 | 0.59 | 0.73 | 7×64, 6×256, 14×1,024, 14×8,192, 15×65,536 |
| 256 (0.36 ms) | 23.3 | 0.54 | 0.64 | 7×256, 14×1,024, 14×8,192, 15×65,536 |
| 1,024 (1.45 ms) | 5.86 | 0.47 | 0.55 | 15×1,024, 14×8,192, 15×65,536 |
| 4,096 (5.8 ms) | 1.54 | 0.39 | 0.46 | 15×4,096, 31×32,768 |
| 16,384 (23 ms) | 0.47 | 0.32 | 0.35 | 7×16,384, 15×65,536 |
| 65,536 (93 ms) | 0.21 | 0.21 | 0.21 | 16×65,536 (uniform is best) |

- **"Latency" here is the time to fill the first block.** The first level's own computation comes on top: a processor that is fully
  loaded needs a second block period for it, so the delay is then twice the figure (Gardner makes the same point for any block
  convolver). The two right-hand rules are Gardner's own two schemes [gardner1995]: with a total delay D, a block of size B at tap d
  needs d + D ≥ B if computing takes no time (his "minimum-cost" plan, which he calls completely impractical) and d + D ≥ 2B if it may take one block
  period (his "uniform demand" plan).
- **True zero delay** needs D = 0, so the first 2B₀ taps must run as a direct FIR. For this filter that is cheap only with a small B₀: 128 direct
  taps plus 6×64, 6×256, 14×1,024, 14×8,192, 14×65,536 cost 0.90 GFLOP/s in all, 1.35 with B₀ = 256 and 3.4 with 1,024
  (`scripts/aes_papers_check.py`, `aes_papers_check.out`, class (e)).
- **Gardner's plan** is a direct head of 2N taps, then blocks N, N, 2N, 2N, 4N, 4N, … with N = 32, the size where a block transform first beats the
  direct form in his count. Each input spectrum serves both blocks of a pair, and half of it comes from the size below. On the filter above
  his doubling costs 1.49 GFLOP/s from 64-tap blocks (1.17 with the half-size reuse) against 0.73 for the optimum: 2.0× (1.6×), in line with García.
- **His cost figure should not be quoted for long filters.** He gives "approximately 34 log₂ n − 151" multiplications per output and from it
  427 for 128K taps (against 68 for one large block with 6 s of delay). Summing his own Table 4 block by block matches that line at n = 256
  to 1,024, the range of his Fig. 6, but gives 519 at 128K and 705 at 2²⁰ (the line: 529). The cost of doubling grows as log² n, not log n (computed here).
- **Low latency is nearly free**: a 0.09 ms block costs only 3.5× the 93 ms one (0.73 against 0.21), where the uniform
  partition costs 450×. Spectral replication takes off another 27–31 %.
- The third column lets a level's result be needed at the instant its input is complete, which no real machine can do; the
  fourth gives every level one full period to finish (a level of block B starts no earlier than tap 2B − B₀), the condition for
  running each level in its own thread. That slack costs 0–25 %.
- **Two block sizes suffice at 5.8 ms**, five at 0.09 ms.
- These are operation counts. The largest FFT in these plans has 2^17 points, still near topic 10's in-cache speed, so the
  counts should hold better here than for one 2^21-point FFT (inference; no non-uniform convolver was built or timed). SSRC ships one ("exponentially increasing the lengths" [ssrc-src]).

## 4. One stage against a cascade (44.1k → 705.6k)

Fix the time span of the sharp filter at 1.486 s (1M taps at 16×) and compare (`cost_calc.out` §3), flops per 705.6k
output sample:

| Plan | Stage 1 | Stage 2 | Direct | Stage 1 by FFT, stage 2 direct |
|---|---|---|---|---|
| one stage ×16 | 1,048,576 taps @ 705.6k | — | 131,072 | 118 (OLS + replication) |
| ×2 then ×8 | 131,072 taps @ 88.2k | 177 taps (180 dB) @ 705.6k | 16,430 | 64 |
| ×8 then ×2 ("-2s"-like) | 524,288 taps @ 352.8k | 29 taps (180 dB) @ 705.6k | 65,566 | 89 |

(Stage-2 lengths are the Kaiser estimate for images of 0–20 kHz, transition from 20 kHz to the first image's lower
edge: 68.2 kHz after ×2, 332.8 kHz after ×8.) The classical result (Crochiere–Rabiner; Table 3.1 of the [engineering page on multistage structures](../../engineering/polyphase-and-multistage.md)) is that
direct cascades save 4–8×; once the long stage is an FFT the saving falls to under 2×, because FFT cost per output is
only logarithmic in N. So at 16× the cascade is a minor optimisation for an FFT implementation, and the reason to
offer both is elsewhere (§5, §6).

## 5. To DSD rates, and why "-2s" exists

HQPlayer's manual (3.14.0 and 5.7.3, identical text) [hqp-manual]: "*-2s — Two stage oversampling. First stage rate
conversion is performed by at least by factor of 8 using the selected algorithm. And further converted to the final
rate using algorithm optimized for conversion of content that has already been processed to at least 8x rate. This
lowers the overall CPU load, while preserving the same conversion quality. Especially useful for highest output
rates." The 5.7.3 manual adds, for many filters, "For SDM outputs, processing is two stages with 16x intermediate
rate" (class (c)). The author, as "Miska" on Audiophile Style (2022-06-29) [as-66159]: "-2s filters are two stage, first
stage using specified filter is always at least 8x before special second stage filter is applied. If the source rate is
high enough that this condition cannot be met, then the second stage is dropped out and only the first stage is
applied. For some filters (where stated), first stage is at least 16x instead. This is totally different from DACs with
multi-stage filters, since on DACs the first stages are dropped out as input rate increases. Here last stage is dropped
out." The manual's poly-sinc-ext2 entry (quoted on the Roon forum, 2019): "two stages with minimum factor of 16 before
applying special second stage. If difference between source and output rates is less than 32x, operates as a single
stage" [roon-6061]. History: Signalyst's news for HQPlayer Desktop 3.4.0 (2014-09-04): "Redesigned '-2s' oversampling
filters now offering equivalent technical performance compared to 'non-2s' versions" [signalyst-news] — i.e. before
3.4.0 the -2s second stage was measurably worse; since then the vendor claims what §6 computes is possible.

Computed for 44.1k → 256× = 11.29 MHz (`cost_calc.out` §4), the PCM rate before a DSD256 modulator, keeping the 1.486 s
span:

| Plan | Taps | FFT size | GF/s per channel | Filter spectrum memory (double, per channel) |
|---|---|---|---|---|
| one stage ×256 by FFT | 16,777,216 | 2^25 | 1.51 | 2^24 complex × 16 B = 256 MiB |
| one stage ×256 direct | 16,777,216 | — | 1480 | 128 MiB of taps |
| ×8 FFT (524,288 taps) then ×32 direct (434 taps, 180 dB) | | 2^20 | 0.04 + 0.32 = 0.36 | 8 MiB |
| ×16 FFT (1,048,576 taps) then ×16 direct (205 taps, 180 dB) | | 2^21 | 0.08 + 0.29 = 0.37 | 16 MiB |

So at the highest rates the two-stage plan is ≈ 4× cheaper in flops and 16–32× smaller in memory, and its second stage
is a short polyphase filter whose quality is set by its own stopband (≥ 180 dB is cheap because the transition is
hundreds of kHz wide).

**What HQPlayer does** is known only from the maker's words above: they describe this plan, with an intermediate rate of
at least 8× or 16×. The second stage's length and window are not published.

## 6. Quality: what a cascade changes and what it does not

Class (a)/(f):
- **Frequency response.** The cascade's response is the product: in-band it is the first stage's response times the
  second's passband ripple (tiny for a wide-transition stage); out of band each stage's images are suppressed only by
  its own filter. With a sharp first stage and a second stage of ≥ the first stage's attenuation, the result equals
  the single stage to within the second stage's ripple. Computed here (`scripts/twostage_check.py`,
  `twostage_check.out`): a 262k-tap Kaiser (200 dB) single stage at 705.6k against the same design at 352.8k plus a
  33-tap ×2 (200 dB): 1.4·10⁻⁹ dB apart in 0–20 kHz, −197.5 dB apart in 20–22.05 kHz, worst image −195.8 dB; with a
  35-tap 220 dB second stage, −228/−213 dB. An elliptic IIR half-band in the same place needs 4 coefficients and its
  group delay varies by 44 ns across 0–20 kHz.
- **Time response.** The impulse response is the convolution of the two; the second stage's response is tens of
  samples long at the high rate (µs), so the pre/post-ringing is the first stage's. A cascade does not shorten
  ringing; it only moves the cost.
- **Arithmetic.** Fewer operations at the high rate means less accumulated rounding; with double precision either
  way the difference is far below 24 bits (the FFT error table of the [engineering page on FFT convolution](../../engineering/fft-convolution.md); topic 10).
- **What a cascade cannot do** is be "apodizing" or reshape the transition in the second stage: all band-edge behaviour
  is fixed by stage 1. r8brain's measured shortfall (`code-libraries.md` §3) is the failure mode: a later stage whose
  stopband does not cover the images of everything stage 1 passed.
- **Single-stage advantage**: one design, one window, no inter-stage ripple, an exactly known end-to-end response;
  useful when the filter is the object of listening comparisons and must be the same at every output rate (with
  -2s, the first stage is the same at 8× regardless of the final rate).

## 7. Latency and seeking

Linear-phase 1M taps at 16×: group delay 0.74 s, plus the FFT block (up to 1.49 s unpartitioned). For file playback
the delay is irrelevant except at start, seek and track change; there the player must either prime the filter
(compute N/2 outputs ahead) or accept a gap. Partitioning (16 partitions → 93 ms block) or a minimum-phase filter
(delay of a few ms) cut the time to first sound; libsoxr's minimum-phase VHQ measured 0.12 ms pre-peak
(`code-soxr-and-sox-rate.md` §11).

## 8. Beyond flops

Measured by topic 10: a 2^21–2^25-point FFT does not fit in cache, the real cost is memory traffic, and the FFT library
falls from 45 GFLOP/s in cache to 5–8 GFLOP/s past 2^21 points. Partitioning with P = 4 is the fastest plan for a
million-tap filter there; P = 16 is about 17 % slower than no partition (§3). Multiple channels share nothing in the filter path but share the filter spectrum; GPUs
(HQPlayer's CUDA offload) are well suited to the large FFTs.

## 9. Converting the whole signal with one FFT ("giant FFT")

For a file, the block can be the whole track. Välimäki and Bilbao [valimaki-bilbao2023] (read in full) take one FFT of the entire
signal, lengthen the spectrum with zeros (or cut it), halve the bin at the old Nyquist frequency on each side, and transform back
at the new length. Any rational ratio P/Q works if the signal is padded to a multiple of Q; the only arithmetic is two FFTs and a
scale. Their results: an error of 2.8·10⁻¹⁴ on a tone with a Gaussian envelope; a round trip over a 52-minute signal with a peak
error of −88 dB, all of it next to Nyquist (below −195 dB after a 20 kHz low-pass); a 2^27-point FFT in 3.4 s. The
artefact they report is **ringing at the old Nyquist frequency that spreads over the whole signal**, because the cut is a brick wall. They
taper the top of the spectrum with a cosine; Salmi and Välimäki [salmi2026] (read in full) replace the cosine by a "double
Dolph–Chebyshev" taper that falls below −150 dB in 6.45 ms for a taper 5 % of the band wide, 91 % shorter than the cosine's.

**What is the method's own error, and what is not.** Brückl and Schönle [brueckl2026] (read in full) derive the untapered
method's exact kernel, a periodic sinc. Its output is the plain, infinitely long sinc interpolation plus copies of that same result
shifted by whole block lengths. So the *only* error against the ideal sinc is time-domain aliasing (wrap-around). The
Nyquist ringing is not the FFT's: the plain sinc rings identically. The wrap-around error is zero on the original sampling instants, does not
depend on the target rate, is largest near the two ends, and can be bounded in seconds by one correlation. What sets it is the
signal's level near Nyquist. Their measurements, with a target of −120 dB per sample:

| Signal at 44.1 kHz | Zeros needed at each end |
|---|---|
| Music, 206 s, spectrum ≈ −70 dB at Nyquist | 1,500 (34 ms); without them only the ends are above the target |
| Music, 295 s, ≈ −100 dB at Nyquist, no silent edges | 10⁵ (2.3 s) sufficed |
| White noise, 10⁷ samples | 10⁷, as long as the signal |
| The same noise after an order-50 low-pass (−60 dB) | 10⁴ gave −130 to −150 dB |

They judge by error size alone (no listening test) and advise a low-pass before *decimation*, after which padding is usually unnecessary.

Checked here on signals with known answers (`scripts/giant_fft.py`, `giant_fft.out`, class (e); 44.1→48 kHz, 13.7 s, tapers from 20 to
22.05 kHz):

| Test | No taper | Cosine taper | Kaiser-integral taper (180 dB) |
|---|---|---|---|
| Tone with a Gaussian envelope, 1 kHz / 20 kHz | −219 / −194 dB | same | same |
| 15 kHz tone switched on and off: peak error 1 ms inside the edges | −45 dB | −72 dB | −55 dB |
| 5 ms inside | −58 dB | −112 dB | **−195 dB** |
| 100 ms inside | −84 dB | −187 dB | −195 dB |
| 500 ms inside | −97 dB | −198 dB | −198 dB |
| Click on the last sample, seen 10–20 ms after the *start* | −63 dB | −128 dB | −232 dB |

The no-taper column is therefore the brick wall's ringing, not wrap-around. Checked (`scripts/aes_papers_check.py`): on the same 15 kHz tone the plain sinc
sum has the same error (−44.9, −57.6 and −83.4 dB at 1, 5 and 100 ms), and the giant FFT differs from it by only −126 dB (−112 dB in the
file's last 2 ms). The last row of the table is the wrap-around.

What it shows (class (e)+(a)):
- **The giant FFT is a windowed-sinc filter, not a way round one.** The taper's inverse transform is the window. Without a
  taper there is no window: it is the bare sinc, made periodic, and the ringing falls only 6 dB per doubling of distance; with a Kaiser taper it is a
  Kaiser-windowed sinc of ≈ 6 ms, and past that span only rounding is left. The same trade holds: a taper twice as narrow rings twice
  as long. A million-tap filter with a 10–50 Hz transition is the same object as a giant FFT with a 10–50 Hz taper. Topic 02 derives the
  same from the other side (`../02-fir-design-long-filters/optimal-design-methods.md` §7).
- The −194 to −198 dB floors are the double-precision rounding of the test tone's phase, not the method's.
- **The signal wraps round**: the end of the track rings into its start. With a taper, pad with silence for longer than the taper's response (milliseconds).
  Without one there is no fixed length: it runs from 34 ms to the length of the signal in the table above, so compute the bound or use a taper.
- **For a player** it means the whole track must be known before the first sample, two transforms of 2^24–2^27 points with their
  memory (a 5-minute track at 705.6 kHz is 2.1·10⁸ samples, 1.7 GB in double per channel), and no way to follow a live
  input. It buys nothing over overlap-save with the same response, except simplicity: exact rational ratios with no
  polyphase bank. Its natural place is offline conversion and as a *reference* to test a real-time converter against.
