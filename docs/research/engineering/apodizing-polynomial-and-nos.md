# Apodizing, polynomial interpolators and NOS DACs

## What is established

**Apodizing (Craven).**

- **Primary references.** P. G. Craven, "Antialias Filters and System Transient Response at High Sample Rates", J. Audio Eng. Soc. 52(3):216–242, 2004, and "Controlled Pre-response Antialias Filters for Use at 96 kHz and 192 kHz", AES 114th Convention, 2003 [A2-craven2004; A2-craven2003]. The apodizer must be at zero where the recording's own filter *begins* its transition. Craven offers filters for 96k and 192k only and calls the room at 44.1/48k "little freedom"; audibility is stated as conjecture. Full account: [apodizing](../dsp/04-phase-time-domain-apodizing/apodizing.md).
- **The patent's summary.** The best primary-adjacent account is in the Craven/Stuart patent WO2014108677A1 [A2-wo2014108677]. It describes apodising as "cascading the brickwall filter with another lowpass filter" to obtain "a much wider 'transition band' such as 20kHz-48kHz", giving "a considerably more compact impulse response". It cites Craven 2004 §3.6 for "the replacement of a linear phase filter by a minimum-phase filter … with no pre-ring. However the post-ring is thereby increased and the first 'main lobe' of the impulse response becomes broad."
- **Droop correction (same patent).** It describes Craven's minimum-phase droop corrector. Convolve the droop with its time reverse; expand the reciprocal "as a power series in the neighbourhood of z=1" to get a maximally flat linear-phase corrector giving "twice the correction, in decibel terms". Factor that into polynomials, keep the minimum-phase half, and normalise to unity DC gain. The patent credits this method to Craven 2004 §3.6, "building on" Wilkinson (IEE Proc-G, 1991).
- **Mechanism (inference, consistent with the patent text).** The upstream antialias (decimation) filter of a 44.1k recording rings at about fs0/2. An apodizing reconstruction filter that is at zero before that filter's transition begins removes that ringing: the system's transient response is then set by the apodizer's own (wider, gentler, often minimum-phase) transition and no longer by the steepest filter in the chain.
- **Practice (secondary, a lead only).** A review of a commercial player using Craven's filter reports a frequency response "dead flat 20Hz to 19kHz" that "drops like stone at 20kHz", "maybe 0.5dB at the nominal band edge", with no pre-echo [A2-colloms-hificritic]. At 44.1k the passband therefore has to give up roughly the 20–22 kHz region.

**Polynomial ("closed-form") interpolators.**

- **Lagrange, the maximally flat FIR fractional delay.** Lagrange coefficients set the error's derivatives to zero at ω = 0: Σ_k kⁿ h(k) = Dⁿ for n = 0…N, a Vandermonde system whose solution is h(n) = Π_{k=0,k≠n}^{N} (D − k)/(n − k) [A2-laakso1996, eqs. 37–42]. Order 1 is linear interpolation, h = (1 − D, D). The OCR of the scanned text gives "Lagrange interpolation has several advantages: easy explicit formulas for the coefficients, very good response at low [frequencies]". The approximation bandwidth "grows very slowly when the filter order is increased", and "if a 4-tap Lagrange FD filter is not good enough … it may be better to use an LS-based FIR filter design" [A2-laakso1996, Design Guide 1]. Even-length Lagrange filters are exactly linear-phase at d = 0.5 but have a zero at ω = π [A2-laakso1996].
- **B-splines.** These are repeated convolutions of the drop-sample (ZOH) kernel [A2-niemitalo2001, §2.1]. Hence H(f) = sinc^(n+1)(f/fs) exactly. They do not interpolate the sample points: they smooth, so their passband needs pre-emphasis. The spectral envelope falls at (number of continuous derivatives + 1) × −6 dB/octave [A2-niemitalo2001].
- **Hermite (Catmull-Rom), 4-point 3rd-order** (x-form, from Niemitalo): c0 = y0; c1 = ½(y1 − y−1); c2 = y−1 − 5/2·y0 + 2y1 − ½y2; c3 = ½(y2 − y−1) + 3/2·(y0 − y1); out = ((c3x + c2)x + c1)x + c0 [A2-niemitalo2001, §6.4].
- **Farrow structure.** If every coefficient is a polynomial in the fractional delay μ, h(n, μ) = Σ_k c_k(n) μ^k, then y = Σ_k μ^k (c_k ∗ x). That is K+1 fixed FIRs combined by Horner's rule, which supports continuously variable delay [A2-farrow1988; structure as in A2-laakso1996]. The Farrow paper itself was not fetched.
- **Niemitalo's key point.** Polynomial interpolators are adequate only **after** a discrete oversampling stage. "A hybrid solution is to first oversample the input by a simple ratio using discrete methods and then interpolate this oversampled data using a polynomial interpolator" [A2-niemitalo2001, §1]. His quality measure is a "modified SNR": images weighted by a "pinking" filter (−3 dB/octave), after ideal pre-emphasis of the passband [A2-niemitalo2001, §3].

**Table 5.1.** Selected modified-SNR values from Niemitalo's summary table [A2-niemitalo2001, §7].

| Oversampling before the polynomial | Linear 2p1o | Hermite 4p3o | Lagrange 4p3o | B-spline 4p3o | Lagrange 6p5o | B-spline 6p5o | Best "optimal" 6p5o |
|---|---|---|---|---|---|---|---|
| 2× | 19.1 | 23.5 | 27.7 | 38.2 | 35.2 | 57.3 | 111.4 |
| 4× | 33.8 | 44.2 | 52.8 | 67.6 | 70.9 | 101.4 | 149.3 |
| 8× | 47.0 | 64.0 | 77.7 | 94.1 | 107.5 | 141.1 | 185.4 |
| 16× | 59.7 | 83.1 | 102.2 | 119.3 | 144.1 | 179.0 | 221.5 |
| 32× | 72.0 | 101.8 | 126.6 | 143.9 | 180.5 | 215.9 | 257.8 |

His rule of thumb is that for linear interpolation each doubling of oversampling adds about 12.3 dB (84.3 dB at 64×, extrapolated to 145.8 dB at 2048×).

**NOS (non-oversampling) DACs and the zero-order hold.**

- A NOS DAC holds each code for one sample period T = 1/fs. Its output is the sample train convolved with a rectangle of width T, so the response is H(f) = e^(−jπf/fs) · sinc(f/fs), where sinc(x) = sin(πx)/(πx) [A2-jos-sinc for the function; the ZOH result is textbook].
- This means a pure delay of T/2 (linear phase, no phase distortion) and a magnitude droop of |sinc(f/fs)|. The droop is −3.92 dB at fs/2. Nulls fall at every multiple of fs. The images at k·fs ± f are **not removed**, only weighted by |sinc|.

## Formulas

```
ZOH / NOS:   H(f) = exp(-j*pi*f/fs) * sin(pi f/fs)/(pi f/fs)
             droop_dB(f) = 20 log10 |sin(pi f/fs)/(pi f/fs)|;  droop(fs/2) = 20log10(2/pi) = -3.922 dB
             image of f at k*fs +- f has gain |sinc((k*fs +- f)/fs)| relative to the baseband 0 dB
Inverse-sinc pre-emphasis (digital, passband only): G(f) = (pi f/fs)/sin(pi f/fs)

B-spline order n at rate fs:  H(f) = sinc(f/fs)^(n+1)   (n = 0 ZOH, 1 linear, 3 cubic, 5 quintic)
Lagrange FD (order N, delay D):  h(n) = prod_{k=0..N, k!=n} (D-k)/(n-k)
Farrow:  y(m) = sum_{k=0..K} mu^k * (c_k * x)(n_m)   (K+1 fixed FIRs, Horner in mu)
```

## Numbers

**Table 5.2.** ZOH droop and image gain at each DAC rate.

| DAC rate | Droop at 10 kHz | Droop at 20 kHz | ZOH gain at image of 20 kHz (fs − 20k) | ZOH gain at image of 1 kHz |
|---|---|---|---|---|
| 44.1k (true NOS) | −0.748 dB | **−3.168 dB** | −4.79 dB (at 24.1 kHz) | −32.7 dB |
| 88.2k | −0.184 | −0.748 | −11.4 | −38.8 |
| 176.4k | −0.046 | −0.184 | −18.1 | −44.9 |
| 352.8k | −0.011 | −0.046 | −24.5 | −50.9 |
| **705.6k** | −0.0029 | **−0.0115** | **−30.7** (at 685.6 kHz) | −57.0 |
| 48k | −0.629 | −2.640 | −5.6 | −33.5 |
| **768k** | −0.0024 | **−0.0097** | −31.5 | −57.7 |

The droop at 20 kHz shrinks 4× (in dB) for each doubling of rate, since sinc(x) ≈ 1 − (πx)²/6: −3.17 dB at 44.1k, −0.0115 dB at 705.6k.

**Table 5.3.** Images left at 705.6k after the ZOH and a simple analogue low-pass (Butterworth, gains combined).

| Analogue filter | Loss at 20 kHz | Full-scale 20 kHz → image at 685.6 kHz | 1 kHz → image at 704.6 kHz |
|---|---|---|---|
| None | 0 | −30.7 dB | −57.0 dB |
| 1st order, 100 kHz | −0.170 dB | −47.5 dB | −74.0 dB |
| 2nd order, 100 kHz | −0.0069 dB | −64.2 dB | −90.9 dB |
| 3rd order, 100 kHz | −0.0003 dB | −80.9 dB | −107.8 dB |
| 2nd order, 60 kHz | −0.053 dB | −73.0 dB | −99.8 dB |
| 3rd order, 60 kHz | −0.0060 dB | −94.2 dB | −121.1 dB |

**Table 5.4.** Polynomial kernels used as the final interpolator: gain at 20 kHz and at the first image (rate − 20 kHz), with the oversampling factor counted relative to 44.1k.

| Kernel | Factor | Gain at 20 kHz | First image |
|---|---|---|---|
| Linear | 2× | −1.50 dB | −22.8 dB |
| Linear | 16× | −0.023 dB | −61.4 dB |
| Cubic B-spline | 4× | −0.74 dB | −72.2 dB |
| Cubic B-spline | 16× | −0.046 dB | −122.9 dB |
| Quintic B-spline | 8× | −0.28 dB | −146.8 dB |
| Quintic B-spline | 16× | −0.069 dB | −184.3 dB |

**What upsampling ahead of a NOS R-2R DAC does** (derived from Tables 5.2 and 5.3).

1. **Moves the images.** Fed at 44.1k, the DAC puts the first image of a 20 kHz tone at 24.1 kHz at only −4.8 dB. No analogue filter can remove that without wrecking the 20 kHz passband. After a digital ×16 filter, the content between fs0/2 and 705.6k − fs0/2 is the digital filter's stopband (≥ 150–180 dB down). The first images the DAC itself creates sit at 705.6k ± f, i.e. ≥ 683.5 kHz, where the ZOH already gives −30.7 dB and a gentle analogue filter adds 30–60 dB more.
2. **Makes the droop negligible.** −3.17 dB at 20 kHz becomes −0.0115 dB. A digital inverse-sinc (passband only) can trim even that to exact flatness at no cost, folded into the FIR coefficients.
3. **Makes the analogue post-filter simple.** A 2nd–3rd-order filter at 60–100 kHz is enough. The R-2R ladder then runs at 1.42 µs per sample (705.6k), so its settling and glitch behaviour (from the DAC datasheet) sets the real limit. That is outside this part.

## What it means for a build

- Upsampling to 705.6k/768k before the NOS R-2R is what makes the NOS DAC viable: −0.0115 dB droop, images pushed to ~700 kHz. Fold an exact inverse-sinc of the ZOH into the passband of the FIR design (≈ +0.0115 dB at 20 kHz) if a flat response is a goal.
- An apodizing option for 44.1k sources costs passband above about 19 to 20 kHz; read the topic page above before building one.
- Use polynomial or Farrow interpolators only for an asynchronous or arbitrary-ratio tail after ≥ 8–16× FIR oversampling. A quintic B-spline (with pre-emphasis) or Niemitalo's 6p5o "optimal" kernel gives > 180 dB there. They are never a substitute for the main ×16 FIR.
- Check the analogue post-filter of the DAC: a 2nd-order filter at ≤ 100 kHz keeps full-scale images below about −64 dB, which protects the downstream amplifiers from ~700 kHz energy.
