# Prior art in the offline English Wikipedia (dump of 2026-06)

Source for everything below: `wikipedia_en_all_nopic_2026-06.zim`, read offline.

- **Quotes** are blockquoted in the dump's flattened plain-text form (LaTeX duplicates left out, `[…]` marks a cut).
- **My own arithmetic or inference** is marked "(inference)". It is not something Wikipedia says.
- **How absence was tested:** (a) regex greps over the full text of about 100 fetched articles; (b) the ZIM's built-in full-text index, which covers the whole dump, for the rare terms. For multi-word queries only the top 40 results were checked by regex, so "not in the dump" is firm for single rare words (Signalyst, libsoxr: 0 matches) and "not found" for concepts.
- Pictures are not in the dump. The window article's sidelobe levels may sit in its figures; the text does not have them.

## Bottom line

Wikipedia documents the building blocks of long interpolation filters: sinc interpolation, windowed-sinc FIR design, cosine-sum windows, and FFT block convolution. It cites the Heinzel 2002 report on flat-top windows. It does not have tap counts anywhere near a million.

## Articles

### Whittaker–Shannon interpolation formula (also reached as "Sinc interpolation")
The ideal that every such filter approximates:
> x ( t ) = ∑ n = − ∞ ∞ x [ n ] s i n c ( t − n T T )

> This is equivalent to filtering the impulse train with an ideal ( brick-wall ) low-pass filter with gain of 1 (or 0 dB) in the passband.

Dates given:
> The formula dates back to the works of E. Borel in 1898, and E. T. Whittaker in 1915

### Nyquist–Shannon sampling theorem
> Neither method is numerically practical. Instead, some type of approximation of the sinc functions, finite in length, is used. The imperfections attributable to the approximation are known as interpolation error .

### Sinc filter
The sinc with a free cutoff:
> h L P F ( t ) = 2 B L sinc ⁡ ( 2 B L t )

Windowing it is described as the usual practice:
> Sinc-in-time filters must be approximated for real-world (non-abstract) applications, typically by windowing and truncating an ideal sinc-in-time filter kernel , but doing so reduces its ideal properties. [ 2 ]

Footnote 2 is Smith 1999, "Windowed-Sinc Filters", pp. 285–296.

### Finite impulse response ("Window design method")
> In the window design method, one first designs an ideal IIR filter and then truncates the infinite impulse response by multiplying it with a finite length window function .

> The ideal frequency response is often an ideal, rectangular low-pass, and the corresponding IIR is a sinc function .

> Working backward, one can specify the slope (or width) of the tapered region ( transition band ) and the height of the ripples, and thereby derive the frequency-domain parameters of an appropriate window function.

Kaiser windows are said to give "closed form relationships", but the formulas are not printed. There is no tap-count estimate. The largest FIR example is "5th order/6-tap".

### Window function
General cosine-sum form:
> Cosine-sum windows This family, which generalizes the raised-cosine windows , is also known as generalized cosine windows. [ 32 ] w [ n ] = ∑ k = 0 K ( − 1 ) k a k cos ⁡ ( 2 π k n N ) , 0 ≤ n ≤ N .

Use in filter design:
> Windows are sometimes used in the design of digital filters , in particular to convert an "ideal" impulse response of infinite duration, such as a sinc function , to a finite impulse response (FIR) filter design . That is called the window method . [ 7 ] [ 8 ] [ 9 ]

Flat top, presented as a measurement window:
> A flat top window is a partially negative-valued window that has minimal scalloping loss in the frequency domain. That property is desirable for the measurement of amplitudes of sinusoidal frequency components. [ 17 ] [ 39 ] However, its broad bandwidth results in high noise bandwidth and wider frequency selection, which depending on the application could be a drawback. Flat top windows can be designed using low-pass filter design methods, [ 39 ] or they may be of the usual cosine-sum variety

The article links flat tops and filters only in that last direction: filter design makes the window.

Cosine-sum windows with printed coefficients:

| Window | Terms incl. a0 | Coefficients |
| --- | --- | --- |
| Blackman | 3 | 0.42, 0.5, 0.08 (exact: 7938/18608, 9240/18608, 1430/18608) |
| Nuttall, continuous first derivative | 4 | 0.355768, 0.487396, 0.144232, 0.012604 |
| Blackman–Nuttall | 4 | 0.3635819, 0.4891775, 0.1365995, 0.0106411 |
| Blackman–Harris (this dump prints a 3-term version) | 3 | 0.4243801, 0.4973406, 0.0782793 |
| Flat top, "the Matlab variant" | 5 | 0.21557895, 0.41663158, 0.277263158, 0.083578947, 0.006947368 |
| Rife–Vincent class I | 2 and 3 | 1, 1 and 1, 4/3, 1/3 (orders to K=4 "are tabulated" in a cited source) |

- **The only flat top with coefficients has 5 terms.**
- **Sidelobe levels in dB:** none in the text for these windows. It gives fall-off rates only (Hann about 18 dB per octave, exact Blackman 6 dB/oct, truncated Blackman 18 dB/oct).
- **Heinzel 2002** is cited as footnote 17, including for the flat top:
> Heinzel, G.; Rüdiger, A.; Schilling, R. (2002). Spectrum and spectral density estimation by the Discrete Fourier transform (DFT), including a comprehensive list of window functions and some new flat-top windows (Technical report).

- **Kaiser:** "a typical value of α is 3"; main-lobe width `2√(1+α²)` DFT bins. **DPSS:** maximises main-lobe energy concentration.

### Spectral leakage
Cites the same Heinzel report. It gives no coefficients.

### Kaiser window
Gives the formula, `β = πα`, and first null at `√(1+α²)/L`. It has **no** β-from-attenuation rule, no transition-width rule and no tap-count estimate (grep for attenuation, transition and dB: nothing).

### Reconstruction filter
> In the case of windowed sinc filters, the frequency response of the reconstruction filter can be understood in terms of the frequency response of the window […] Among these, the Lanczos window and Kaiser window are frequently praised.

(In the article's image-processing section.) For 44.1 kHz audio:
> both audio filters block as much as possible above 22 kHz and pass as much as possible below 20 kHz.

It also names Gaussians and B-splines as reconstruction kernels.

### Sample-rate conversion (also reached as "Audio resampling")
Windowed sinc is stated to be the common choice for audio, and longer is stated to be closer to ideal:
> Commonly used are: zero-order hold (for film/video frames), cubic (for image processing) and windowed sinc function (for audio).

> windowed sinc approximates a brick-wall filter (it approaches the desirable brick-wall filter as the number of points increases)

Cutoff convention for 44.1/48 kHz conversion:
> the low-pass filter should be set to 22.05 kHz.

Player software is mentioned generally (foobar2000 is the example):
> the media player software itself may implement high-quality audio resampling algorithms, but uses more CPU resources.

External links include polynomial and Farrow resampling.

### Julius Smith
The clearest attribution of windowed-sinc audio rate conversion:
> At ICASSP 1984, Smith introduced windowed-sinc interpolation for high-quality, time-varying sampling-rate conversion. This method has been widely adopted in commercial sample-rate converters [ 12 ] and open-source software such as libsamplerate. [ 13 ]

Cited: Smith and Gossett 1984, "A Flexible Sampling-Rate Conversion Method".

### Upsampling
Zero-stuff and low-pass (`L−1` zeros), and the polyphase form:
> Impulse response coefficients taken at intervals of L […] form a subsequence, and there are L […] such subsequences (called phases ) multiplexed together.

> In some multi-processor architectures, these dot products are performed simultaneously, in which case it is called a polyphase filter.

Placing the cutoff below Nyquist (no number is given):
> Realizable low-pass filters have a transition band where the response diminishes from near unity to near zero. So in practice the cutoff frequency is placed far enough below the theoretical cutoff that the filter's transition band is contained below the theoretical cutoff.

### 44,100 Hz; Compact Disc Digital Audio; Anti-aliasing filter
> The 44.1 kHz sampling frequency allows for a 2.05 kHz transition band.

> in practice an upper frequency limit of 20 kHz is specified in order to leave a transition band for the required low-pass anti-aliasing filter .

> CD audio filters the signal to a passband edge of 20 kHz, with a stopband Nyquist frequency of 22.05 kHz and sample rate of 44.1 kHz. The narrow 2.05 kHz transition band requires a compromise between filter complexity and performance.

The midpoint of that band is 21,025 Hz (my arithmetic); Wikipedia never states it.

### Digital-to-analog converter
The one concrete audio oversampling filter length found:
> In 1982, Philips described such a system in detail. [ 2 ] A 16-bit, 44.1 kHz input is first applied to a digital interpolation filter and oversampled by a factor of four to 176.4 kHz. The interpolation filter is a 96-tap finite impulse response network.

> digital interpolation followed by conversion and a relatively simple analog filter, became standard practice in CD playback

### Oversampling; Delta-sigma modulation
> digital interpolation is used to add additional samples between recorded samples, thereby converting the data to a higher sample rate, a form of upsampling .

Delta-sigma modulation says upsampling with an interpolation filter "is often the first step prior to performing delta-sigma modulation in DACs".

### Transition band
Length against steepness, qualitatively only:
> For a higher order filter, the transition bandwidth is narrower than for a lower order filter.

> For anti-alias filters in A/D converter systems, the transition bandwidth sets the time-domain smearing of the recovered signal. [ 2 ]

### Overlap–add method; Overlap–save method; Convolution
Running a long filter:
> the overlap–add method is an efficient way to evaluate the discrete convolution of a very long signal

The pseudocode picks an FFT size of "8 times the smallest power of two bigger than filter length M". The worked example is M = 201, N = 1024: 13.67 complex multiplications per output sample against up to 201 directly. Overlap–save has the same treatment. Convolution points to both, and to hybrid block methods for zero latency.

### Half-band filter
> When multiple octaves of reduction are needed, a cascade of half-band filters is common.

> That makes it possible to design a FIR filter whose every other coefficient is zero

The cascade is described for rate reduction. Upsampling mentions a half-band filter for `L = 2`, but no upsampling cascade.

### Ringing artifacts; Gibbs phenomenon; Pre-echo
> the ideal low-pass filter, while possessing the desired frequency response, necessarily causes ringing artifacts in the time domain.

> A general solution is to use a window function on the sinc filter, which cuts off or reduces the negative lobes: these respectively eliminate and reduce overshoot and ringing.

> Thus only the ( anti-causal ) echo before the transient is heard, and the phenomenon is called pre-echo .

Pre-echo on filters with no response before the main impulse (the minimum-phase idea, though it does not use the term):
> many sound processing systems use filters where all of the response occurs after the main impulse, rather than linear-phase filters.

No article found relates tap count to the length of pre-ringing.

### Minimum phase; Linear phase; Cepstrum
> the natural logarithm of the magnitude of the frequency response (the "gain" measured in nepers , which is proportional to dB ) is related to the phase angle of the frequency response (measured in radians ) by the Hilbert transform .

That is the mathematical basis of converting a linear-phase filter to minimum phase. No conversion recipe was found. Cepstrum has it only as a footnote title:
> "Real cepstrum and minimum-phase reconstruction - MATLAB rceps"

Linear phase states that symmetric FIR coefficients give exact linear phase.

### Apodization; Master Quality Authenticated
> An apodizing filter can be used in digital audio processing instead of the more common brick-wall filters, in order to reduce the pre- and post- ringing that the latter introduces. [ 1 ]

> It is common for consumer DACs to include user selectable filters, including apodization filters intended to improve time domain transient response without knowledge of the production filters

No coefficients, cutoffs or design method.

### Gaussian filter
> Gaussian filters have the properties of having no overshoot to a step function input while minimizing the rise and fall time.

It covers truncation, windowing and FFT implementation. Audio oversampling is not mentioned.

### Infinite impulse response; Interpolation; Cascaded integrator–comb filter; Polyphase quadrature filter
- **IIR:** meets a given specification with a lower order than an FIR.
- **Interpolation:** defines DSP interpolation as rate conversion by digital filtering and cites Crochiere and Rabiner 1983.
- **CIC:** another multirate interpolator, usually with a compensating FIR.
- **Polyphase quadrature filter:** a filter bank, not a resampler. It gives a base low-pass of "10×N ... 24×N taps".

### Direct Stream Digital: the only mention of HQPlayer in the dump
> JRiver Media Center , Roon, [ 29 ] HQPlayer and Neutron Music Player are all able to handle DSD files of up to DSD512 rate fully natively.

Nothing about its filters.

### SoX; JRiver Media Center; Music Player Daemon
SoX lists sample-rate adjustment and shows a `rate` command; it says nothing about the filter design. JRiver's version table lists "Sox Resampler". Music Player Daemon lists libsamplerate.

## What is not there

| Looked for | Result |
| --- | --- |
| A filter of around a million taps, or even thousands | Not found; the longest real audio example is 96 taps |
| An article on HQPlayer or Signalyst | None. HQPlayer has one passing mention, Signalyst 0 matches |

**Not in the dump as articles** (titles tried): HQPlayer; Signalyst; libsamplerate; Secret Rabbit Code; Chord Electronics (also "Chord El…", "Chord (…"); Farrow filter; Windowed-sinc filter; Asynchronous sample rate converter; BruteFIR; Trinnov; Wadia Digital; Benchmark Media Systems.

**Redirects with no text of their own:** Flat top window, List of window functions, Blackman window, Window design method, Brick-wall filter.

## Closing table

| Subject | In Wikipedia? | Where |
| --- | --- | --- |
| Sinc interpolation formula | **Yes** | Whittaker–Shannon interpolation formula: "x ( t ) = ∑ … x [ n ] s i n c ( t − n T T )" |
| Windowed-sinc FIR design | **Yes** | Finite impulse response, "Window design method"; Sinc filter: "typically by windowing and truncating"; Julius Smith: ICASSP 1984 for audio |
| Cosine-sum and flat-top windows in general | **Yes** | Window function: general K-term formula; one flat top with 5 terms |
| Tap count against transition width | **Qualitative only** | Transition band: higher order, narrower band. No formula |
| About a million taps | **No** | Longest audio example 96 taps (Digital-to-analog converter) |
| A cutoff between 20 kHz and Nyquist | **Principle only** | 20 kHz and 22.05 kHz edges in Anti-aliasing filter. Upsampling: put the cutoff below Nyquist |
| Polyphase or single-stage interpolation | **Yes** | Upsampling: Eq.1 (one filter, any integer L) and "polyphase filter" |
| FFT (overlap-add) convolution | **Yes** | Overlap–add method; Overlap–save method; Convolution |
| Minimum-phase conversion | **Partly** | Minimum phase: log-magnitude and phase are a Hilbert pair; Cepstrum: a footnote title. No recipe |
| Gaussian filters | **Yes, not for audio oversampling** | Gaussian filter; Reconstruction filter |
| Half-band cascades | **Yes, for rate reduction** | Half-band filter: "a cascade of half-band filters is common" |
| Apodizing filters | **Yes, concept only** | Apodization, "Apodization in digital audio"; Master Quality Authenticated |

Read, nothing further relevant: Sinc function, Downsampling, Polyphase matrix, Convolution theorem, Fast Fourier transform, Filter design, Digital filter, Bandlimiting, Low-pass filter, Linear filter, Parks–McClellan, Remez, Roll-off, Stopband, Passband, High-resolution audio, Super Audio CD, Meridian Audio, PS Audio, 1-bit DAC, CD player, Digital room correction, foobar2000, Two-dimensional window design, Hilbert transform, Discrete-time Fourier transform.
