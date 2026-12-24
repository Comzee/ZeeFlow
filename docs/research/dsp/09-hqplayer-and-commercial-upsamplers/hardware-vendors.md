# Hardware upsamplers and DAC makers: what each does to the samples

**Summary.** Every high-end maker with its own digital filter fits one of five patterns: (1) **long linear-phase FIR**
at Nyquist (Chord WTA, MSB, Linn, Mola Mola's single filter, Bricasti's linear option); (2) **short or slow filters
favouring time response** over image rejection (Wadia's spline "DigiMaster" 1988–1993, T+A's Bézier, Ayre's minimum
phase, dCS Filters 3–6, Holo's OS mode, Rockna's "hybrid"); (3) **apodizing** in Craven's 2004 sense (Meridian
808.2 from January 2008, Ayre "Measure", Auralic "Precise/Dynamic"); (4) **everything to a 1-bit or few-bit high-rate stream**
in-house (dCS Ring DAC 5-bit 2.8/3.1 MHz, EMM/Meitner MDAT 1-bit DSD1024, Playback Designs, Marantz MMM 11.2 MHz,
Mola Mola PWM 3.125 MHz, Accuphase MDSD); (5) **transient-adaptive** processing (Meitner IDAT 1993, EMM MDAT2).
HQPlayer covers patterns 1–4 in software; its manual describes no transient-adaptive filter. None of these makers publishes a
window or NTF; dCS argues that a ~100-tap ADC filter makes a much longer replay filter gain little [dcs-filtering].

Contents
1. Vendor table
2. Notes by vendor
3. What the measurements show
4. Observations

---

## 1. Vendor table

(c) vendor claim, (b) third-party measured. "Rate" = internal processing or conversion rate.

| Maker / product | Filter / upsampling | Conversion | Key figures | Sources |
| --- | --- | --- | --- | --- |
| dCS (Ring DAC; Vivaldi, Rossini, Bartók, Varèse, Lina) | user Filters 1–6 per rate: linear-phase (1, 2) to "slightly better transient response" (3, 4) and shorter/asymmetric; Mapper settings; DXD/DSD upsampling in upsampler boxes | Ring DAC: 5-bit at 2.822/3.072 MHz, element rotation ("Mapper") | dCS's own 904 ADC filter: "around 100 taps … 20dB at Nyquist … little to be gained from using a much longer filter on replay" (c) | [dcs-filtering; dcs-filters-qa; sph-dcs-*] |
| Chord (Rob Watts) | WTA windowed sinc, 26k–4M taps, 16Fs + 256Fs stages | Pulse Array, 4–20 elements, linear interpolation to 2048Fs | see `chord-pggb-and-megatap-upsamplers.md` | [chord-products] |
| MSB (Discrete, Premier, Select) | "high-order linear phase type with unusually long pre/post echoes", DSP + FPGA, "customised for each sample rate from 44.1kHz to 768kHz", 30 kHz cut-off for all rates from 88.2k up | discrete R-2R ladder modules | 114 dB A-wtd; R-2R "ripples" at −15 to −50 dBFS (b) | [hfn-msb-*] |
| EMM Labs / Meitner (DA2i, MA3, DV2) | MDAT/MDAT2: 2x, then 8x, then 16x (256x total) to 11.29/12.29 MHz, transient detection "using a 'history' of only a few samples", "linear phase by design but … much reduced time-domain ripples" | MDAC2: discrete 1-bit at 1024x (45.16/49.15 MHz), "possibly fifth" order NS (Stereophile's guess) | 0.00017 % THD 1 kHz; 115.5 dB A-wtd (b); Meitner IDAT (1993): switched minimum-phase IIR / linear FIR on transients; patent US 5,388,221 (1992) | [hfn-emm-da2i*; sph-emm-da2i-meas; hfn-meitner-ma3; sph-meitner-interview; archimago-auraengine-2026] |
| Wadia (X-32, 121; founded 1988 by Don Moses) | "DigiMaster"/"French Curve": spline-based time-domain interpolation, patented (US5075880, US5226000) | multiple DACs at 8x→32x | "just one cycle of ringing" but weak image rejection and top-octave droop (b) | [sph-wadia-*; gamma-wadia-interview; pat-US5226000] |
| Theta (Mike Moffat) | own 8x DSP filter (129 MIPS of Motorola DSPs) instead of the NPC chip | multibit | Moffat on time-domain optimisation | [sph-theta-genv; gamma-theta-moffat] |
| Mola Mola (Bruno Putzeys; Tambaqui) | upsampling to 32-bit/3.125 MHz, single linear-phase filter "reaching full stop-band suppression at 26kHz" (b) | noise-shaped PWM, 32-stage shift register at 100 MHz = 32-tap FIR DAC, 4th-order I/V filter | S/N 130 dB (c) | [sph-molamola-*; hfn-molamola-tambaqui-reprint] |
| Bricasti (M1, M3, M21) | M1: seven linear-phase filters differing in frequency response; M3: linear and minimum phase at 8x, "same 105dB stopband" | AD1955 / dual-mono | (b) | [sph-bricasti-*; hfn-bricasti-m3-lab] |
| Linn (DS/DSM, Organik) | Xilinx Virtex-4 FPGA up-sampler to 352.8/384k (705.6/768k for Katalyst); "linear-phase" (Linn contrasts it with half-band designs) after trying "linear-phase, minimum-phase, apodizing"; Organik: Linn's own discrete DAC. Linn's stated aim is a filter "fully attenuating at the Nyquist frequency", which by this folder's vocabulary is an apodizing linear-phase design | Organik discrete | (c) | [linn-upsampling-wiki; linn-organik-wiki; linn-blog-organik] |
| T+A (DAC 8, DAC 200, SDV 3100 HV) | FIR Long, FIR Short (linear phase), Bézier/IIR, Bézier (minimum phase), NOS 1/2. DAC 200 at 20 kHz (48k media): FIR Long −0.1 dB and >100 dB image rejection; FIR Short −3.6 dB, 7.5 dB rejection; Bézier/IIR −2.2 dB with a +0.8 dB peak at 13 kHz; Bézier −4.4 dB; NOS −3.5/−3.2 dB (b) | separate "True 1-Bit" DSD converter | (b) | [hfn-ta-*; sph-ta-dac8-meas] |
| Ayre (QB-9, MP) | "MP" minimum-phase filters on custom DSP/FPGA: "Measure" = Craven apodizing (−100 dB at 22.05 kHz), "Listen" = apodizing + slow roll-off | chip DAC | (c) | [ayre-mpfilter-tech; ayre-mp-filter; sph-ayre-qb9-meas] |
| Meridian (808.2/808i.2, introduced CES January 2008) | the product that brought the word **apodizing** to playback (after Craven, JAES March 2004): CD upsampled to 88.2k then to 176.4k/24 with "a null at 22.05kHz", minimum phase, 48-bit DSP | chip DAC | asymmetric impulse (b) | [sph-meridian-8082*] |
| Auralic (Altair, Sirius/Vega) | ESS chip with custom filters Precise, Dynamic, Balance (linear phase) and Smooth (minimum phase), stopband 99, 83, 14 and 18 dB; Sirius G2.1 Dynamic/Precise "linear phase/apodising … 122-124dB" | ESS | (b) | [hfn-auralic-*] |
| Lumin (X2) | "Lumin Discrete DAC" on Altera Cyclone IV FPGAs; "Qrono" medium-tap minimum-phase filter | ESS bypass | (b) | [hfn-lumin-x2-boxout] |
| Accuphase (DC-1000 etc.) | ESS ES9038PRO, one chip per channel with its 8 internal converters paralleled ("MDS++"); "MDSD": DSD doubled in rate then a moving-average filter (delay elements) removes HF noise | chip | (c) | [accuphase-*] |
| Esoteric (Master Sound Discrete DAC, D1X SE) | two FPGAs, 64-bit processing, 32 discrete elements (MELF resistors + flip-flops) per channel | discrete multi-element ΔΣ | (c) | [phileweb-esoteric-msdd; hth-esoteric-d1xse] |
| Marantz (SA-10, "MMM") | MMM-Stream: 2 SHARC DSPs + CPLD oversample and ΔΣ-modulate all PCM to 1-bit 11.2/12.3 MHz; MMM-Conversion: analogue FIR of resistors | discrete 1-bit FIR | (c) | [phileweb-marantz-*] |
| Playback Designs (Andreas Koch) | 44.1k → 16FS PCM → DSD at 5.6 MHz → ×8 → about 45 MHz, FPGA "dedicated to the analog section" | discrete 1-bit | (c) | [theear-koch; hifiadvice-pd-mpd8] |
| Holo Audio (May, Spring) | OS mode: minimum-phase filter; OS/DSD mode converts to DSD; NOS mode; up to 1.536 MHz PCM | discrete R-2R + DSD ladder | (b) | [sph-holo-may-meas; laako-roon-2023-07-13] |
| Rockna (Wavedream) | "proprietary, high tap-count" filters; a "hybrid" setting said to avoid linear phase's pre-ringing with less post-ringing than minimum phase; FPGA, 160 MHz asynchronous sampling in Wavequest | R-2R ladder; DSD converted to PCM | >100 dB stopband takes "several thousand Hz" (b) | [gs-rockna-wd; hifiplus-rockna-wd; goldensound-mscaler] |
| Totaldac | FPGA, ~0.1 s FIFO reclocking, "cutoff-shift" option | discrete R-2R | (c) | [totaldac-*; 6moons-totaldac3] |
| Nagra (HD DAC) | DSD front end, PCM converted to 1-bit DSD | | analogue section "around 145dB", DSD front end "around 128dB" (c) | [6moons-nagra-hd*] |
| Benchmark (DAC3) | ESS ES9028PRO; high-headroom interpolator with 3.5 dB of intersample headroom (specification table), against overs of about +3 dB | chip | (b)(c) | [benchmark-*] |
| Weiss (DAC501/502, Helios; Daniel Weiss) | DAC502 (2022): no user filter choice: "most high-end DACs … offer choices of multiple output filters … the Weiss DAC 502 offers none of these"; one conventional linear-phase filter with symmetric ringing, −0.3 dB at the top of the band; the DSP effort goes to EQ, crossfeed, XTC, "vinyl emulation"; Helios (ES9038PRO) reviewed 2026 with a linear and a minimum-phase filter | ESS (Helios ES9038PRO) | (b) Stereophile, Australian Hi-Fi; (d) | [weiss-dac502-reviews; weiss-helios-2026] |
| Denon (AL32, Advanced AL32 Processing Plus, Ultra AL32) | Denon: "data interpolation algorithm" for bit-depth and rate expansion; Ultra AL32 manual: "Interpolation processing is performed in an ideal manner by a custom algorithm for data lost from existing data" (no filter description published) | DAC chip (e.g. ESS) | (c), not documented | [denon-al32-manual; denon-ultra-al32] |
| Sony (DSEE 2006, DSEE HX, Extreme 2020, Ultimate 2020) | not an interpolation filter: predicts and adds HF "lost due to compression" in lossy files; HX/Ultimate extend to 192 kHz and 24/32-bit, with "AI" content recognition; disabled when the source is already high quality | phone/Walkman DAC | (c), no technical paper found | [wiki-dsee; sony-dsee] |
| Sony (DSD Remastering Engine: HAP-Z1ES, measured 2014; TA-ZH1ES) | not the same thing as DSEE: converts all PCM to DSD before the converter, to 11.2 MHz in the TA-ZH1ES (c, search extract of Sony's page). Measured with the engine on (HAP-Z1ES): linear-phase filter with a null at half the sample rate, image of a 19.1 kHz tone "totally" suppressed, an ultrasonic noise floor rising "only to a moderate extent" (b) | 1-bit DSD | (b)(c) | [sph-hapz1es-meas; sony-dsdre] |

More makers:

| Maker / product | Filter / upsampling | Conversion | Key figures | Sources |
| --- | --- | --- | --- | --- |
| Weiss **Saracon** (software, offline; a mastering reference) | PCM↔PCM at any standard rate 44.1–384k; PCM→DSD with two upsampling filter modes, "Smooth (Slow transition-band and therefore less pre-echo)" and "No Aliasing"; TPDF and POW-R 1/2/3 word-length reduction | interpolating ΔΣ modulators CRFB6 (most stable), CRFB8V2 (8th order), CRFB10V2 (10th order), optional modulator dither and a stabiliser that resets on overload; DSD64–DSD256 input | THD+N of a 1 kHz tone, vendor-measured in 32-bit fixed point: PCM→PCM −180 to −194 dB; PCM→DSD64 −147 dB (CRFB8V2), −159.5 dB (CRFB10V2); D→P −159 dB (c) | [weiss-saracon-manual; weiss-saracon-page] |
| **PS Audio** DirectStream MK2 (Ted Smith) | everything, DSD included, upsampled synchronously in an FPGA to 56.448 MHz ("20 times the DSD rate"), "hand-written filters" | own ΔΣ to single-bit DSD256 (11.2896 MHz), then a passive transformer-coupled low-pass | "Digital Processing S/N ratio Upsampling > 210dB, volume control and Sigma Delta Modulator: > 330dB" (c, arithmetic only) | [psaudio-ds2] |
| **Schiit** (Yggdrasil, Bifrost, Gungnir; Mike Moffat) | own 8x FIR ("we add 7 new optimized samples between the original ones") from "closed form math — the coefficients are not approximations, the equations solve; the matrices invert"; keeps the original samples, so by construction a Nyquist (interpolating) filter, which cannot attenuate fully at fs/2 (a) | multibit; the announced "Byggy" is delta-sigma: 6 MHz, 7-bit, FPGA driving discrete resistors | none published | [as-schiit-yggy-2025] (quoting Schiit) |
| **Phasure** NOS1 + **XXHighEnd** (Peter Stordiau) | the DAC has no filter; the player's "Arc Prediction" upsamples to 352.8k and above "with zero pre- and post-ringing" (a reviewer's words); the method is not published | 8 × PCM1704U-K multibit | THD+N 0.0018 % at 44.1k Arc-Prediction-filtered to 176.4k (maker's manual, quoted) (c) | [as-nos1; 6moons-xxhighend] |

Saracon matters to this folder as the one commercial converter that prints a full THD+N table and names its modulator
structure (CRFB, a cascade of resonators with distributed feedback). Its 10th-order one-bit figure at DSD64, −159.5 dB,
is close to the "about 160 dB SNR at DSD64" Laako gives for his own [laako-roon-2021-09-09].

## 2. Notes by vendor (selected)

- **dCS** argues the opposite of Chord: the recording ADC's filter dominates; its 904 ADC filter is "around 100 taps
  long" with 20 dB at Nyquist, so "there is little to be gained from using a much longer filter on replay"; and longer
  filters accumulate arithmetic noise in the stopband ("stopband noise rejection is actually starting to degrade")
  [dcs-filtering] (c). (f) The second point is true only for fixed-point coefficient arithmetic.
- **Wadia**'s spline interpolation (Moses et al., first filed 1988-11-08, US5075880; continuation-in-part US5226000,
  granted 1993-07-06): "The interpolating filter primarily fulfills a curve fitting function rather than a frequency domain filtering
  operation" [pat-US5226000]. Stereophile measured "just one cycle of ringing before and after the impulse" with
  poorer ultrasonic rejection and a drooping top octave [sph-wadia-121-meas; sph-wadia-x32-meas]. HQPlayer's
  "polynomial-1/2" (2011) belong to this family.
- **EMM / Meitner**: the transient-adaptive idea has a 33-year history (IDAT 1993 → MDAT2), and HFN measured the
  MA3's response as "ruler-flat" for steady-state but −3 dB/33 kHz for 192 kHz transients [hfn-meitner-ma3] (b).
- **Mola Mola** shows the "FIR DAC" pattern explicitly: PWM edges in 10 ns steps feed a 32-stage shift register at
  100 MHz, summed as a 32-tap analogue FIR [hfn-molamola-tambaqui-reprint]; Marantz MMM-Conversion and (inferred)
  Signalyst DSC1's 33 levels do the same with a 1-bit stream.

## 3. What the measurements show (b)

- Stereophile/HFN measure impulse response, wideband white-noise spectra and 19.1 kHz tone images; they rarely go
  beyond 120 dB, so they distinguish filter *types* (linear/minimum/slow/apodizing) but not the depth at which HQPlayer
  and the open libraries differ. GoldenSound's M Scaler and Rockna tests use long FFT averaging to show the transition
  width (M Scaler >100 dB in <15 Hz; Rockna several kHz) [goldensound-mscaler].
- Image rejection of the "time-domain" designs is poor by construction: T+A FIR Short 7.5 dB and Bézier/IIR "no better",
  Wadia weak, Auralic "Balance" 14 dB and "Smooth" 18 dB; these trade images for ringing [hfn-ta-dac200; sph-wadia-121-meas; hfn-auralic-altair-filters].

## 4. Observations (f)

- The hardware market agrees on nothing about the filter but converges on the converter: in-house high-rate few-bit
  or 1-bit conversion fed by an FPGA/DSP (dCS, Chord, EMM, Playback Designs, Marantz, Mola Mola, Esoteric, Linn).
  That is exactly the slot HQPlayer fills in software for "direct DSD" DACs.
- Apodizing came from Craven (2004) via Meridian (2008) and Ayre (2009); HQPlayer's apodizing families (from 2011's
  onwards) are the software continuation, not an origin. The first HQPlayer filters flagged apodizing are the IIR/FIR
  group and poly-sinc, whose corners lie below Nyquist; minringFIR is non-apodizing, 13 dB down at Nyquist.
- Transient-adaptive filtering is old (1993). PGGB's Dynamic Filtering and AuraEngine (2026) adapt to the *source's* HF
  content instead. What HQPlayer's aclean filters adapt to is not explained (`hqplayer-filters-catalogue.md` §4.12).
