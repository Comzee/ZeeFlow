# Topic 03: Multirate structures and how real sample-rate converters are built

Every sample-rate converter is a lowpass filter applied to a signal whose rate changes, and the engineering is in
not computing what is thrown away. This topic took the theory (polyphase decomposition, multistage design,
half-band and recursive filters, polynomial and table interpolation, fast convolution) and then read the source
code of every open converter in common use (libsoxr and SoX, libsamplerate, r8brain, zita, Speex, FFmpeg, rubato and
CamillaDSP, resampy, SSRC, KFR, PulseAudio, PipeWire, ALSA, Opus, WebRTC, Android, BruteFIR and Jussi Laako's 2005 libDSP),
built and measured them on one yardstick (44.1 kHz → 705.6 kHz, the full impulse response by FFT; then a ratio that needs
coefficient interpolation) and computed the costs and
error budgets that decide how a million-tap upsampler should be built. The short answer: the best open converters
(libsoxr VHQ/32-bit, SSRC high/insane, KFR perfect) are already below any DAC's floor in passband and stopband; they differ from a million-tap
single-stage filter in transition width and time response, not in "accuracy". The default converters of operating
systems, browsers and FFmpeg are not transparent, by design. A million-tap filter is only practical as FFT
convolution, and a two-stage plan (long filter to 8×, short filter after) matches the single stage to −196 dB at a
fraction of the cost at DSD-modulator rates. The topic was checked a second time; [`examination.md`](examination.md) lists what was wrong and what
changed.

## The ten things to know

1. **Seven open libraries have a setting that is 24-bit transparent at 44.1k → 705.6k; no default of an operating system
   is.** Measured worst image of 0–20 kHz: SSRC insane −239 dB, KFR perfect −215, libsoxr 32-bit −205 and VHQ −181, rubato
   Accurate (f64) −200, r8brain default −175, PipeWire's top quality −157, libsamplerate BEST −147.5; against Speex q10 −127,
   zita −116, Android default −87, PipeWire default −81, PulseAudio default −44, FFmpeg swr default −25 dB. The two
   steepest, SSRC insane and KFR perfect, are flat to 21 kHz and −3 dB at 22.01 kHz. → [`comparison.md`](comparison.md) §1.
2. **libsoxr's structure is the model design**: a DFT stage (×2, or ×4 in the ×16 plan) that carries the sharp filter at the lowest rate,
   then cheap stages; a planner that sizes each stage from an attenuation budget; double-precision engine above
   20 bits; coefficient interpolation sized by "6.02·(p+1) dB per bit of phase index". → [`code-soxr-and-sox-rate.md`](code-soxr-and-sox-rate.md)
   §4–§7, §10–§11.
3. **Defaults hide surprises.** FFmpeg's swresample ignores `cutoff` when upsampling (−6.02 dB at 22.05 kHz, −25 dB at
   24.1 kHz); PulseAudio's `soxr-vhq` runs libsoxr's variable-rate float engine, so every `soxr-*` method is the same
   ≈ 120 dB, 20.6 kHz converter; ALSA uses Speex quality 3 when alsa-plugins is installed, else linear interpolation;
   PulseAudio defaults to `speex-float-1`, and its own manual page documents an mq/hq/vhq quality ladder that the
   running code does not have; PipeWire's documented "150 dB" is the far stopband, not the band edge.
   → [`code-libraries.md`](code-libraries.md) §6, [`code-system-and-voice-resamplers.md`](code-system-and-voice-resamplers.md) §1–§3.
4. **r8brain's ×16 cascade falls 25–35 dB short of its own attenuation setting**, because the planner takes the third
   half-band from the table meant for ×3 chains, whose stopband only covers content up to 14.7 kHz. Changing that one
   condition restores the specification (−174.8 → −206.7 dB, proved by a patched build). The author's change log calls it a 3 %
   speed-up. → [`code-libraries.md`](code-libraries.md) §3.
5. **Table interpolation follows one law**: interpolating a stored kernel with a polynomial of order p cuts the
   error 6.02·(p+1) dB per doubling of the phase count. Measured at a ratio that uses every phase: libsoxr VHQ −188 dB and
   r8brain −207 dB, flat with frequency; libsamplerate BEST −149 dB at 1 kHz but −140 at 20 kHz, the mark of its 12-bit
   position. Exact phases (any 2^k ratio) have no such error. → [`arbitrary-ratio-and-asrc.md`](arbitrary-ratio-and-asrc.md) §2, [`code-libraries.md`](code-libraries.md) §11.
6. **Polynomial interpolators only work after oversampling**: Lagrange 3rd order reaches −106 dB only after ×16,
   5th order −149 dB after ×16, 7th order −144 dB after ×8 (computed); hence the SRC4192's "×16, resample, decimate"
   and de Soras' hybrid. A polynomial *designed* for the band does 35 dB (order 3) to 78 dB (order 5) better at the same
   size: −156 dB after ×8 and −186 dB after ×16 with 17 multiplies. Its degree sets the limit. From 44.1 kHz the cheapest 24-bit split is a half-band ×2
   and a longer kernel (≈ 100 multiplies per output). Downsampling needs the
   *transposed* form. An ASRC needs ≈ 0.5 ps rms of timing accuracy (23.6 fractional bits) for −144 dB at 20 kHz; the AD1890's
   2^16 phases give −98 to −100 dB, as its designers wrote. → [`arbitrary-ratio-and-asrc.md`](arbitrary-ratio-and-asrc.md) §3–§7.
7. **In the cheapest cascade the first stage is ×2 and carries the bill.** A search over every factorisation of ×8 to ×256
   finds 5–7× fewer multiplies than one stage at ×16 and 8–48× at ×64–×256; for a steep filter 90 % of the work is in the first
   stage, so the later factors hardly matter, and three stages are within 4 % of the best. Recursive (allpass) half-bands
   need 4–6× fewer multiplies than FIR ones (and double-precision coefficients past ≈ 140 dB) but bend the phase by ≈ 270 µs towards 20 kHz at 88.2 kHz, and by only 44 ns as the last ×2 at
   705.6 kHz. For 150 dB of image rejection a CIC droops 10.5 dB at 20 kHz when fed 88.2 kHz, and 0.06 dB when fed 705.6 kHz (order 5: 153 dB).
   → [`multirate-theory.md`](multirate-theory.md) §4, §6, §8.
8. **A million taps needs FFT convolution**: 92 GFLOP/s per channel direct against 0.15 (overlap-save) or 0.08
   (spectral replication, libsoxr's trick) at 16×. Low latency is nearly free with a *non-uniform* partition: 5.8 ms for
   0.46 GFLOP/s and 0.09 ms for 0.73, against 1.5 and 94 with equal blocks (optimal plans computed; the method reproduces
   García's published optimum exactly). Those delays are block-fill times, up to double on a fully loaded processor; true zero delay costs 0.90. These are operation counts: topic 10 measured 3–5× less speed out of cache, replication
   saving 36 % rather than half, and 4 partitions as the fastest plan. → [`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) §2–§3.
9. **"-2s" is a cost tool, not a different sound**: a 33-tap second stage makes the cascade equal to the single stage within
   10⁻⁹ dB in band and −196 dB at every image; at 256× it costs ≈ 4× fewer flops and 16–32× less memory. HQPlayer's manual
   describes the same plan, with an intermediate rate of at least 8× or 16×.
   → [`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) §4–§6.
10. **libDSP 5.0.2 (2005), an earlier public library by HQPlayer's author, already had both strategies** — a single zero-stuffed FFT
    filter and a recursive ×2 cascade; re-implemented here, its default FFT
    resampler is limited to ≈ −97 dB by circular wrap-around (the smoothing window spans the whole FFT block, while
    75 % overlap protects only ±3N/8), confirmed on the library itself (−96.6 dB). → [`code-system-and-voice-resamplers.md`](code-system-and-voice-resamplers.md) §9.

## Settled, contested, open

**Settled** (theory and measurement agree): put the sharp transition in the lowest-rate stage (Crochiere–Rabiner);
polyphase saves exactly the up-sampling factor; table and polynomial errors follow 6·(order+1) dB per doubling;
float coefficients cap a converter near −135 to −157 dB; a whole-signal ("giant") FFT converter is a windowed-sinc filter like any other, with the same trade between transition and
ringing, and its only error of its own is wrap-around at the ends (Brückl & Schönle 2026); FFT convolution is the only practical way to apply 10^5–10^7
taps; a cascade with an adequate second stage is numerically the single stage.

**Contested** (judgement, not settled by numbers): whether a transition straddling Nyquist (Speex, zita, PipeWire,
swr) is acceptable because music has little energy at 22 kHz (the designers' view) or a defect (the 24-bit view);
whether minimum-phase or very long linear-phase filters sound different (topics 04/05); whether r8brain's
specification ("minimal difference between the loudest input signal component and the produced aliasing artifacts")
is met when band-edge content is involved.

**Open**: CoreAudio's "Mastering" (`'bats'`) design; the speed of a non-uniform convolver at a million taps (counted, not
timed); the infinitewave plots (geo-blocked, Canada only).
→ [`open-questions-and-ideas.md`](open-questions-and-ideas.md).

## What this means for our chain (ranked)

1. **Test our FFT convolver for block error first**: compare with exact double linear convolution on white noise and
   a 20 kHz sine; anything above ≈ −200 dB is a bug (wrap-around, block edges, float spectra). libDSP's −97 dB is an
   example. ([`open-questions-and-ideas.md`](open-questions-and-ideas.md) §1.1)
2. **Use spectral-replication overlap-save** for the long filter (forward FFT at the input rate): half the
   operations, 36 % less time as topic 10 measured. ([`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) §2)
3. **For 8–16× PCM, a single FFT stage is affordable** (0.08–0.15 GFLOP/s per channel at 1M taps); for 64–256×
   (a modulator's input) use a two-stage plan: long FFT filter to 8× or 16×, then a 30–430-tap exact-phase polyphase
   stage designed for ≥ 200 dB. ([`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) §4–§5)
4. **Never let the OS resample** (PulseAudio, PipeWire, ALSA plug); open the device at the stream's rate.
   ([`code-system-and-voice-resamplers.md`](code-system-and-voice-resamplers.md))
5. **For 2^k ratios use exact phases, no coefficient interpolation and no ratio tracking**; arbitrary-ratio machinery
   (and its error budget) is only for a receiver whose DAC clock is not slaved to the sender.
   ([`arbitrary-ratio-and-asrc.md`](arbitrary-ratio-and-asrc.md) §7–§8)
6. **If a reference converter is needed for A/B tests, use libsoxr 32-bit (`-b 32`, or FFmpeg `resampler=soxr:precision=32`)**,
   with float or 32-bit output (its 16-bit dither is broken on Windows, [`code-soxr-and-sox-rate.md`](code-soxr-and-sox-rate.md) §9);
   not FFmpeg's default, not r8brain at ×16 without the one-line repair. For a *steep* reference (−3 dB at 22.01 kHz) use SSRC
   "insane". ([`comparison.md`](comparison.md) §1)
7. **Partition the long filter in 4** for speed (topic 10), and further only if seek or start latency matters; then use a
   non-uniform partition, never many equal blocks. For linear phase the filter's own N/2 delay dominates anyway.
   ([`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) §3, §7)
8. **If a receiver must follow a drifting clock**, the filter set only changes every few tens of milliseconds at crystal
   tolerances, so the converter can be a fixed FIR bank plus a short polynomial. ([`arbitrary-ratio-and-asrc.md`](arbitrary-ratio-and-asrc.md) §3)

## Deep documents

| Document | What it holds |
|---|---|
| [`multirate-theory.md`](multirate-theory.md) | Noble identities, polyphase, rational ratios, multistage optimisation with an exhaustive search, Nyquist/half-band filters, recursive allpass half-bands (HIIR's closed form, computed), WDF, CIC and sharpened CIC (computed), filter banks as SRC uses them |
| [`arbitrary-ratio-and-asrc.md`](arbitrary-ratio-and-asrc.md) | Smith–Gossett tables and the 6·(p+1) dB law (computed), Farrow, transposed, modified and Newton structures, designed kernels, Lagrange/Hermite/B-spline/optimal/Erup–Gardner–Harris (computed image tables), hybrids, AD1890 (from its designers' paper), SRC4192, Beckmann–Stilson, timing budgets |
| [`fast-convolution-and-staging.md`](fast-convolution-and-staging.md) | Direct vs FFT vs spectral replication vs partitioned, optimal non-uniform partitions, whole-signal FFT conversion, latency against cost, one stage vs cascade, DSD rates, why "-2s", quality equivalence (computed) |
| [`code-soxr-and-sox-rate.md`](code-soxr-and-sox-rate.md) | libsoxr and SoX `rate` read line by line: recipes, designer, planner, DFT and poly stages, half-bands, phase, engines, traced stage plans, measurements, every `rate` option |
| [`code-libraries.md`](code-libraries.md) | libsamplerate, r8brain, zita, Speex, FFmpeg swr (and its soxr path), rubato/CamillaDSP, resampy, SSRC, KFR: structure, design, measurements at ×16 and at an interpolated ratio |
| [`code-system-and-voice-resamplers.md`](code-system-and-voice-resamplers.md) | PulseAudio, PipeWire, ALSA, Opus/SILK, WebRTC, Android, CoreAudio, BruteFIR, libDSP 5.0.2 (with its wrap-around limit) |
| [`comparison.md`](comparison.md) | The cross-converter table, against a million-tap single stage, how to read src.infinitewave.ca |
| [`open-questions-and-ideas.md`](open-questions-and-ideas.md) | Ranked tests, questions for topics 02/04/05/09/10, what was not done |
| [`examination.md`](examination.md) | The examination: faults found, gaps, numbers re-run, contradictions, changes, what is unsettled |
| [`sources.md`](sources.md), [still to read](../still-to-read.md) | Every key; what is still to read |
| `scripts/` | `measure_src.py` and `measure_real.py` (drivers and how to build them: `drivers/BUILD.md`), `soxr_trace*.py`, `compute_protos.py`, `theory_calc.py`, `poly_kernels.py`, `kfr_proto.py`, `cost_calc.py`, `libdsp_sim.py`, `twostage_check.py`, `multistage_opt.py`, `farrow_design.py`, `nupols_cost.py`, `giant_fft.py`, `asrc_timing.py`, `exam_checks.py`, `valenzuela_check.py`, `aes_papers_check.py`, `franck_check.py`, `lists_check.py`, with their `.out` files |

Pointers: filter design maths → topic 02; phase and apodizing → topic 04; audibility → topic 05; HQPlayer's own filters
→ topic 09; numerics, FFT precision and SIMD → topic 10; decimation/ADC-side SRC → topic 12.
