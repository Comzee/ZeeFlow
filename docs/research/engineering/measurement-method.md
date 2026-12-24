# Measuring a finished chain

## What is established

### Null testing: bit-exact digital nulls against analogue nulls

- **A digital null is binary.** If the receiver's output stream (captured on the digital side, e.g. a USB or S/PDIF capture of what reaches the DAC) is sample-identical to the engine's reference output, the residual is exactly zero and the transport is proven transparent for that test. No perceptual argument is needed. This needs:
  - (a) a capture point after the last digital processing;
  - (b) deterministic engine output (fixed dither seed or dither off for the test; bit-exact libm, FMA and rounding per [Floating point that gives the same bits](floating-point-reproducibility.md));
  - (c) alignment by searching the capture for the reference's first N samples. Integer sample offsets only: both ends share one clock domain because the capture device is slaved, or it records the bitstream.

  This is a synthesis. It follows from the fact that a lossless transport must reproduce the integers.
- **An analogue null measures how far apart two analogue captures are after correcting level, delay and drift.** Its depth is set by:
  - gain mismatch: a residual of `20·log10(|10^(Δ/20) − 1|)`, so 0.01 dB gives −58.8 dB and 0.001 dB gives −78.8 dB (computed here);
  - time misalignment: `20·log10(2·sin(π·f·τ))`, so 1 ns at 10 kHz gives −84 dB and 10 ps gives −124 dB (computed here);
  - clock drift between DAC and ADC: 1 ppm is 1 µs of misalignment per second, which ruins a null within a second unless it is resampled out (computed here);
  - the noise of both captures.
- **DeltaWave** (a free null comparator; documentation used as a **lead only**) [H-deltawave-lead]:
  - It lists "Phase correction … fractional phase offset down to 1/1000 of a sample", "Clock Drift correction", level-difference correction, filtering and notch.
  - It offers a perceptually weighted residual metric (the "PK Metric": 400 ms STFT windows, ISO 226 equal-loudness weighting, ERB smoothing).
  - The author's own example shows a naive RMS null of −9 dBFS for two time-offset 1 kHz sines that are perceptually identical. That is why alignment, not raw subtraction, is the method.
  - It has not been independently validated (no paper found).
- **Meyer and Moran (JAES 2007)** is the standard example of a loop-insertion null by listening rather than subtraction [H-meyer-moran2007]:
  - They inserted a 16/44.1 A/D/A loop into high-resolution playback.
  - Results "were the same as chance: 49.82%. There were 554 trials and 276 correct answers."
  - The exception was silence at high gain: with "14 dB of gain" over the reference level, two subjects scored 10/10 on the CD loop's higher noise floor.
  - Lesson: **noise floors are detectable at gain long before signal differences are.** Test at matched, realistic gain and also report the idle noise separately.

### Loopback captures

- **Digital loopback.** Capture the receiver's output stream with a second, independently clocked digital capture device (S/PDIF/AES3 receiver, or a USB capture interface slaved to the incoming S/PDIF). Then compare against the reference bit for bit. Dunn's AN-5 describes the AES3 interface measurements: intrinsic jitter, jitter transfer, receiver jitter tolerance and data handling [H-dunn-an5, "The Digital Interface" chapter]. Its "Determining data handling characteristics" section is the formal version of a bit-transparency check.
- **Analogue loopback.** DAC → analyser ADC (or an audio analyser). Use a high sample rate (≥192 kHz) so out-of-band images and noise-shaped noise above 20 kHz are visible. AES17-style in-band numbers then use a 20 kHz low-pass filter (see "Noise and dynamic range").

### Jitter: theory, the J-test, audibility

- **Modulation model** (Dunn) [H-dunn-an5, "Frequency-Domain Model"]:
  - Sampling with jitter `Δt = (J/2)·sin(ω_j t)`, where J is the peak-to-peak jitter, applied to `A·cos(ω_i t)` gives, under small-angle approximations, two sidebands at `ω_i ± ω_j` of amplitude `A·J·ω_i/4`.
  - Single-sideband ratio: `R_ssb = 20·log10(J·ω_i/4)`.
  - Summed over both sidebands, with rms jitter `J_n` in ns and tone frequency `f_i` in kHz: `R_dsb = 20·log10(J_n·f_i) − 104 dB` (eq. 9).
- **Time-domain bound** [H-dunn-an5]. A full-scale 20 kHz sine in a 16-bit system has a maximum slope of `2πFA = 4.1 LSB/ns`. "One might conclude that the jitter level should be no more than 244 ps peak", but that "limit is fairly arbitrary". Ashihara et al. give the same style of bound as 121.4 ps for 16-bit at 20 kHz [H-ashihara2005].
- **Wide-band jitter aliases.** Jitter wider than the sampling band aliases. 200 kHz of jitter bandwidth sampled at 48 kHz raises in-band jitter density by `10·log10(200/24) = 9.2 dB` [H-dunn-an5].
- **J-test** (Dunn; signal definition) [H-dunn-an5, "Sampling Jitter / Data Jitter Susceptibility"; also H-dunn-1994, H-dunn-tn23]:
  - It is an AES3 test signal "developed to maximize the coherence of data patterns while at the same time providing a basic high-level stimulus tone".
  - Component 1 is an undithered period-4-sample square (`C00000 C00000 400000 400000`), which band-limited "represents a sine wave of amplitude −3.01 dB FS" at fs/4 (12 kHz at 48 kHz).
  - Component 2 is "an undithered 24-bit square wave of amplitude 1 LSB" (`000000`/`FFFFFF`) at fs/192 (250 Hz at 48 kHz), "synchronous with the AES3 channel status block of 192 samples".
  - The combined cycle is `C00000 C00000 400000 400000 (x24)` then `BFFFFF BFFFFF 3FFFFF 3FFFFF (x24)`.
  - Data-jitter sensitivity shows as sidebands at fs/4 ± fs/192 and their odd multiples (±750, ±1250 Hz …).
  - Dunn's worked example: 125 Hz sidebands about 70 dB below the tone (67 dB for both together) correspond to `antilog(−(104−67)/20)/12 ≈ 6 ns rms` of sampling jitter.
  - The J-test targets **interface data-pattern jitter** (AES3/S/PDIF clock recovery). In a chain where the DAC clock is local and the data arrives over USB async or a network of its own, it is still a useful **stimulus**: a high-level fs/4 tone plus a low-rate LSB toggle. But the mechanism it was designed to provoke does not exist (inference).
- **Audibility evidence:**
  - **Benjamin and Gannon** (AES 105th Convention, 1998, preprint 4826). **Read in full since; the primary corrects the summaries that follow:** the tone was a full-scale 20 kHz tone with sinusoidal jitter at 17 kHz, injected at the digital interface of a DAC that attenuated it by about 14 dB, so about 2 ns rms at the converter's own clock (computed); on four music excerpts chosen to reveal jitter the thresholds ran from 20 to 370 ns. Home: [artefact audibility](../dsp/05-psychoacoustics-audibility/artefact-audibility.md). As summarised by Dunn: "the lowest jitter level at which the jitter made a noticeable difference was about 10 ns rms … with a high level test sine tone at 17 kHz. With music, none of the subjects found jitter below 20 ns rms to be audible" [H-dunn-an5]. As summarised by Ashihara et al.: "thresholds for jitter on program materials ranged from 30 ns to 300 ns" and "sinusoidal jitter as small as 30 ns (r.m.s.) might be detectable under a certain condition" [H-ashihara2005]. The two summaries differ (10–20 ns as against 30 ns); read the preprint before quoting either.
  - **Ashihara, Kiryu, Koizumi, Nishimura, Ohga, Sawaguchi, Yoshikawa, Acoust. Sci. & Tech. 26(1):50–54 (2005)** [H-ashihara2005]:
    - Method: 2AFC with switchable A/B/X, random jitter simulated digitally, and listeners' own systems and materials. Each condition needed 75 % correct to pass to a halved jitter; 3 wrong before 7 right ended the session.
    - Table 1, listeners who discriminated: 2 µs → 23; 1 µs → 11; 500 ns → 6; 250 ns → none. The text extraction renders the first two as "2 ms"/"1 ms"; the halving series makes µs certain, and the text says "all listeners scored more than 75 % correct" at the largest size.
    - Conclusion: "detection threshold for random jitter … is several hundreds ns even for well-trained listeners"; "the maximum acceptable size of jitter would be the order of ns".
    - Nishimura and Koizumi (cited there) "could not detect any jitter larger than 3 ns" in real DA systems.
  - **Dunn's masking-based model** (conservative) [H-dunn-an5]: jitter tolerance is above 100 ns below 100 Hz, about "1 ns (peak) at 500 Hz, falling above this frequency at 6 dB per octave to approximately 10 ps (peak) at 24 kHz, for systems where the audio signal is 120 dB above the threshold of hearing". Dunn himself calls it possibly "overcautious" in light of Benjamin and Gannon. He notes that jitter below 100 Hz is "less audible by a factor of more than 40 dB" than jitter above 500 Hz.

### Multitone and IMD

- **AES17 twin-tone** [H-dunn-an5]:
  - Tones at the upper band edge (normally 20 kHz) and 2 kHz below (18 kHz), each at −6.02 dBFS rms, summing to a full-scale peak.
  - The result is "the ratio of the total output level to the rms sum of the second- and third-order difference frequency components" (2 kHz; 16 and 22 kHz).
  - In-band products up to 4th order fall at 2, 4 and 16 kHz.
- **SMPTE RP120-1983**: 60 Hz + 7 kHz at 4:1. **DIN**: usually 250 Hz + 8 kHz. **CCIF2/DFD** (IEC 60268 and IEC 60118 family): 19 kHz + 20 kHz at 1:1, using only the 2nd-order difference at 1 kHz, so it is blind to odd-symmetric nonlinearity. **CCIF3**: 13 + 14 kHz [H-virtins-imd] (vendor app note; the SMPTE and IEC texts themselves were not read).
- **Multitone TD+N** [H-virtins-imd, H-prism-multitone]:
  - `TD+N = sqrt((V_total² − Σ V_i²) / Σ V_i²)`.
  - Synchronous multitone puts each tone on an exact FFT bin of a rectangular-window buffer. Prism Sound adds: put the tones on **even** bins so that every harmonic and IM product lands on even bins and the odd bins hold only noise. Distortion and noise are then measured separately from one acquisition.
- **Single-tone THD+N per AES17**: quote it "as a ratio to the unfiltered output signal level" [H-dunn-an5].

### Noise and dynamic range

- **Method** (AES17 and IEC 61606 as described by Dunn) [H-dunn-an5]:
  - Apply a −60 dBFS 997 Hz tone, notch it out, band-limit to 20 kHz, and report the residual in dBFS. That "is sometimes called dynamic range" (IEC 61606), with either A-weighting rms or CCIR-468.
  - AES17 itself uses CCIR-RMS weighting for its SNR.
  - Unweighted measurements are "not supported by any standard" but common.
  - "The measurement is useless without knowledge of the bandwidth, weighting filter, or detector."
  - A datasheet's "THD+N at −60 dBFS = 57 dB" corresponds to −117 dBFS, i.e. 117 dB dynamic range (Crystal CS5396 example).
- **Why a tone and not idle-channel noise.** A −60 dBFS tone defeats converters that mute or idle on digital silence. AN-5 makes this argument for ADCs; for the DAC the reason is any auto-mute or zero-detect.
- **AES17 standard low-pass filter.** As implemented in NI's example code: "attenuation should be better than 60 dB for frequencies higher than 1.3·f_upper_band_edge", i.e. ≥60 dB above 26 kHz for a 20 kHz band edge [H-ni-aes17] (a vendor example, not the standard text). The AES17-2020 text itself was not obtained.
- **Weighting.** A-weighting on white noise over 20 Hz–20 kHz reads 2.05 dB lower than unweighted (computed here from the IEC 61672 analytic A-curve). Dunn shows the spread between weightings on flat noise can reach 11.6 dB [H-dunn-an5].
- **Integrating noise from an FFT.** Noise density per Hz = bin level + conversion factor, then add `10·log10(BW)`. Dunn's example: −134 dBFS/bin − 22.7 dB = −156.7 dBFS/Hz; + 43 dB (20 kHz) = −113.7 dBFS [H-dunn-an5].
- **Averaging.** Power averaging reduces the *variance* of the noise floor so discrete spurs stand out. **Synchronous averaging** (time-aligned blocks averaged before the FFT) lowers the incoherent noise itself while keeping components locked to the trigger: "used to find spectral features that are below the level of the noise" [H-dunn-an5]. This is the key tool for packet-timing correlation (below).

### Measuring packet-timing jitter, and showing it does (not) reach the analogue output

- **Timestamps** [H-kernel-timestamping]:
  - Linux `SO_TIMESTAMPING`: `SOF_TIMESTAMPING_RX_HARDWARE`, `TX_HARDWARE`, `RAW_HARDWARE` (report), plus `OPT_ID` (a per-packet counter for UDP; "New applications are encouraged to pass SOF_TIMESTAMPING_OPT_ID … and SOF_TIMESTAMPING_OPT_TSONLY").
  - Hardware timestamps arrive in `scm_timestamping.ts[2]`; `ts[1]` is deprecated. Hardware times are in the NIC's PTP hardware clock (PHC), to be converted in userspace.
  - The driver is configured via `SIOCSHWTSTAMP` with `rx_filter` (e.g. `HWTSTAMP_FILTER_ALL`). The driver may time-stamp more than asked, or return `ERANGE` if it cannot.
  - RX timestamps are generated early, before the socket is known.
  - `TX_SCHED` and `TX_SOFTWARE` deltas expose qdisc queueing delay.
- **libpcap** [H-pcap-tstamp]:
  - Host timestamps suffer interrupt and poll delay, tick resolution, frequency scaling, clock slewing and per-core differences.
  - Adapter timestamps (`PCAP_TSTAMP_ADAPTER`, `ADAPTER_UNSYNCED`) "are usually applied … when the first or last bit of the packet arrives, and are thus more accurate".
  - Default resolution is µs unless `pcap_set_tstamp_precision` asks for ns; with tcpdump, `-j adapter_unsynced --time-stamp-precision=nano`.
- **CM4 and CM5 PHY** (BCM54210PE) [H-jclark-cm4-ptp, a GitHub guide, secondary]:
  - It has a PHC and PTP hardware timestamping, upstreamed after raspberrypi/linux#4151 (2022).
  - It has a SYNC pin that can take an external PPS or **emit a PPS from the PHC**.
  - "the only other inexpensive, easy way to get this functionality is using an Intel i210-T1".
- **Method in the literature:** none found. No source in this survey measures a network-audio transport's packet timing against DAC output spurs. The method below is assembled from the pieces above and is a proposal:
  1. **Wire capture, independent of both ends.** Use a passive tap or a port mirror into a capture host whose NIC hardware-timestamps all received packets (adapter timestamps, ns precision). Mirror ports add their own queueing; a passive tap does not. Derive the inter-arrival series `Δt_k` and the sequence numbers, so loss, resends and feedback show up. Compute the PSD of `Δt_k − mean`.
  2. **End timestamps.** Hardware TX timestamps on the engine NIC (if virtio cannot pass them through, timestamp on the host NIC) and hardware RX timestamps on the receiver PHY, with `OPT_ID` for packet identity.
  3. **Deliberate perturbation.** Make the sender's pacing deviate in a known periodic pattern at `f_p` (e.g. 37 Hz or 1.234 kHz bursts and gaps, or ±X µs jitter injected at `f_p`), well within the buffer so nothing underruns. In a separate run, modulate *network and CPU load* on the receiver (e.g. 1 Hz on/off bursts of unrelated traffic).
  4. **Analogue capture.** Record the DAC output with a long-FFT set-up (e.g. 2^22–2^23 points, Blackman-Harris) and a stimulus of a high-level 11.025 or 12 kHz tone (J-test-like), digital silence with dither, and a multitone.
  5. **Correlate.** Look for spurs at `f_p` and harmonics, sidebands `f_tone ± f_p`, and noise-floor modulation (a periodic rise of the floor in a spectrogram with period `1/f_p`). Synchronous-average the DAC capture at the perturbation period (trigger from the receiver's PHC PPS or a GPIO toggled per perturbation cycle). Components coherent with packet timing then rise out of the noise by `10·log10(K)`.
  6. **Null control.** Repeat with the perturbation off and compare. Report both spectra with identical settings.

  Expected result for an architecture where the DAC clock is the only audio clock (inference): the data path cannot carry packet timing to the DAC, which reads from a buffer on its own clock. What remains are **electrical paths**: supply and ground modulation by the CPU, PHY and USB activity at packet-related rates, and radiated or conducted EMI into the analogue stage. The test measures exactly those. A known adjacent mechanism: the USB 2.0 high-speed microframe rate is 8 kHz (125 µs). Async UAC2 feedback and bulk activity at 8 kHz and 1 kHz are plausible spur sources independent of the network. That is an inference, not taken from a source read here.

### An honest, listening-independent validation plan

- **The ITU-R BS.1116-3 method for small impairments** [H-itu-bs1116-3]:
  - Double-blind triple-stimulus with hidden reference. A is the known reference; the hidden reference and the object are randomly assigned to B and C.
  - A continuous 1.0–5.0 impairment scale (5.0 "Imperceptible").
  - Post-screening of subjects who cannot find the hidden reference.
  - "data from 20 subjects is often sufficient", and more when systems are "nearly transparent".
  - Grade normalisation formula when anchors are omitted.
  - Strict room and loudspeaker requirements.
- **Reiss (JAES 64(6), 2016), meta-analysis of high-resolution audio discrimination** [H-reiss2016]: "18 published experiments … over 400 participants in over 12,500 trials. Results showed a small but statistically significant ability … and this effect increased dramatically when test subjects received extensive training." This shows that small real effects need many trials and trained listeners, and that underpowered ABX "nulls" prove little.
- **Binomial ABX arithmetic** (computed here):
  - For one-sided α = 0.05: 9/10 correct, 12/16, 15/20, 18/25, 26/40, 59/100.
  - Power to detect a listener who is truly 70 % correct is only 0.45 at n = 16 and 0.42 at n = 20. It reaches 80 % at n = 37.
  - A truly 60 % listener needs n = 158 for 80 % power.
  - Meyer and Moran's best single run was "8 for 10, still short of the desired 95% confidence level" [H-meyer-moran2007].

## Formulas

```
Jitter sidebands (sinusoidal jitter, peak Jpk = J/2, tone f):
  each sideband / carrier      = π f Jpk                       -> dBc = 20 log10(π f Jpk)
  Dunn eq.(8): R_ssb           = 20 log10(J ω_i / 4),  J = peak-to-peak
  Dunn eq.(9): R_dsb           = 20 log10(J_n[ns] · f_i[kHz]) − 104 dB   (rms jitter, both sidebands)
Random (white) jitter on a full-scale sine:
  SNR_jitter = −20 log10(2π f σ_t)
Slope bound (Dunn/Ashihara): σ_or_peak ≤ q / (2π f A),  A = 2^(N−1) q  -> 244 ps (16 bit, 20 kHz, Dunn peak); 121.4 ps (Ashihara)
Jitter aliasing gain: 10 log10(B_jitter / (fs/2))
Analogue null depth:
  gain:    20 log10(|10^(Δ_dB/20) − 1|)
  delay:   20 log10(2 sin(π f τ)) ≈ 20 log10(2π f τ)
  drift:   τ(t) = ε_ppm·1e-6 · t  (must be resampled out before subtracting)
FFT noise bookkeeping:
  per-bin level (white noise of total P over BW) = P − 10 log10(BW / Δf) + 10 log10(ENBW_bins)
  noise in band from density: N = N_density(dB/Hz) + 10 log10(BW)
  synchronous averaging of K aligned blocks: incoherent noise −10 log10(K) dB, coherent terms unchanged
  power averaging of K spectra: mean unchanged, std of bin estimate ≈ 4.34/√K dB
AES17 IMD (18 + 20 kHz, each −6.02 dBFS): IMD = rms(P_2kHz, P_16kHz, P_22kHz) / V_total
Multitone TD+N = sqrt((V_total² − Σ V_i²) / Σ V_i²);   tones on even bins -> odd bins = noise only
Dynamic range (AES17 / IEC 61606 style): DR = −(THD+N of a −60 dBFS 997 Hz tone, 20 kHz BW, in dBFS)
Ideal 24-bit, flat TPDF requantisation: SNR_FS = 10 log10(2^47) = 141.5 dB over fs/2; + 10 log10((fs/2)/20 kHz) in-band
Binomial ABX: P(X ≥ k | n, 0.5) < α;   power = P(X ≥ k | n, p_true)
```

## Numbers

**Jitter sideband level per sideband (dBc), sinusoidal jitter of peak amplitude Jpk** (computed here):

| tone \ Jpk | 1 ps | 10 ps | 100 ps | 1 ns | 10 ns |
|---|---|---|---|---|---|
| 1 kHz | −170.1 | −150.1 | −130.1 | −110.1 | −90.1 |
| 10 kHz | −150.1 | −130.1 | −110.1 | −90.1 | −70.1 |
| 12 kHz | −148.5 | −128.5 | −108.5 | −88.5 | −68.5 |
| 20 kHz | −144.0 | −124.0 | −104.0 | −84.0 | −64.0 |

**Random jitter at which a full-scale 20 kHz sine still has a given jitter-limited SNR** (computed here): 7.96 ps rms for 120 dB, 2.52 ps for 130 dB, 0.80 ps for 140 dB. At 10 kHz, 10 ps rms gives 124 dB.

**Audibility anchors:**

| Study | Stimulus | Threshold |
|---|---|---|
| Benjamin and Gannon 1998 (primary) | full-scale 20 kHz tone, 17 kHz jitter | about 10 ns rms at the interface, about 2 ns rms at the clock (computed) |
| Benjamin and Gannon 1998 (primary) | four revealing music excerpts | 20–370 ns at the interface |
| Ashihara et al. 2005 | random jitter on music, own systems | 500 ns: 6 listeners; 250 ns: none |
| Dunn's model (conservative) | worst-case tone, 120 dB SL | >100 ns below 100 Hz; 1 ns pk at 500 Hz; −6 dB/oct to 10 ps pk at 24 kHz |
| Measured real DA systems (Nishimura and Koizumi, via Ashihara) | music | no jitter >3 ns found |

**Analogue null budget** (computed here): 0.01 dB gain error → −58.8 dB; 0.001 dB → −78.8 dB. Delay: 1 ns → −84 dB at 10 kHz and −78 dB at 20 kHz; 10 ps → −124 dB at 10 kHz. Uncorrected 1 ppm drift is 1 µs/s, giving about −24 dB at 10 kHz after 1 s and no null after that.

**FFT resolution and floor** (computed here, Blackman-Harris ENBW 2 bins):

| Capture | Bin width | Length | Per-bin floor for −120 dBFS of white noise in 20 kHz |
|---|---|---|---|
| 192 kHz, 2^20 points | 0.183 Hz | 5.46 s | −167.4 dBFS |
| 384 kHz, 2^22 points | 0.092 Hz | 10.9 s | −170.4 dBFS |

Synchronous averaging gains 12 / 18 / 24 / 30 dB at K = 16 / 64 / 256 / 1024.

**J-test rates** (fs/4 tone, fs/192 LSB toggle):

| fs | Tone | LSB toggle |
|---|---|---|
| 44.1 kHz | 11,025 Hz | 229.6875 Hz |
| 48 kHz | 12 kHz | 250 Hz |
| 705.6 kHz | 176.4 kHz | 3,675 Hz |
| 768 kHz | 192 kHz | 4 kHz |

At the upsampled rates the tone is out of band. For an upsampling chain, generate the J-test at the *source* rate (44.1/48 kHz) so it passes through the engine's upsampler, or build an "in-band J-test" at 705.6/768 kHz with an 11,025/12,000 Hz tone and an fs/192 LSB toggle. The second is an adaptation, not Dunn's.

**IMD stimuli:**
- AES17: 18 + 20 kHz, each −6.02 dBFS. Products at 2, 4, 16 and 22 kHz.
- SMPTE: 60 Hz + 7 kHz, 4:1. Sidebands at 7 kHz ± 60/120 Hz.
- DIN: 250 Hz + 8 kHz.
- CCIF2: 19 + 20 kHz, 1 kHz product.

**Weightings and floors:**
- A-weighting on white noise over 20 Hz–20 kHz: −2.05 dB (computed here). Any SNR or DR figure must state its weighting.
- 24-bit flat TPDF requantisation, full-scale SNR (computed here): 141.5 dB over Nyquist; in a 20 kHz band, 142.3 dB at 48 kHz and 153.9 dB at 705.6 kHz. The digital path is therefore not the noise limit; the NOS R-2R DAC's analogue noise will be.

**ABX table** (computed here):

| n | k for p < 0.05 | k for p < 0.01 | power, true p = 0.7 | power, true p = 0.8 |
|---|---|---|---|---|
| 10 | 9 | 10 | 0.15 | 0.38 |
| 16 | 12 | 14 | 0.45 | 0.80 |
| 20 | 15 | 16 | 0.42 | 0.80 |
| 25 | 18 | 19 | 0.51 | 0.89 |
| 40 | 26 | 28 | 0.81 | 0.99 |
| 100 | 59 | 63 | 0.99 | 1.00 |

80 % power needs n = 37 for p_true = 0.7 and n = 158 for p_true = 0.6.

## A proposed acceptance plan (a synthesis, with numbers)

Each test uses fixed scripts and has a pass/fail number.

1. **T1 Transport bit-exactness (digital null).**
   - Set-up: engine with deterministic output (fixed dither seed, or dither off for this test). Capture the receiver's ALSA output (a digital capture after the USB interface's S/PDIF out if it has one; otherwise the receiver's own ALSA loopback copy, which proves less).
   - Content: a 1-hour corpus at each family rate plus edge cases (track boundaries, seek, pause/resume, volume ramps).
   - Pass: **0 differing samples** after integer alignment, 0 underruns or overruns (from the receiver's counters), and the resend count reported.
   - Repeat under induced packet loss of 0.1 % and 1 % (netem on the engine side) to prove that resends recover bit-exactly.
2. **T2 Same output everywhere.** The engine's output is the same on every build and host, compared by sha256 per track (see [Floating point that gives the same bits](floating-point-reproducibility.md)'s determinism). Pass: identical hashes.
3. **T3 Analogue baseline (per DAC and per USB interface)**, all at 0 dBFS = reference level. Measured at a ≥192 kHz analyser rate and reported in 20 kHz bandwidth both unweighted and A-weighted:
   - frequency response 20 Hz–20 kHz;
   - THD+N at 997 Hz at −1 and −20 dBFS;
   - dynamic range (−60 dBFS 997 Hz, AES17 style);
   - AES17 18+20 kHz IMD; SMPTE IMD;
   - multitone TD+N with even-bin tones;
   - idle noise spectrum;
   - out-of-band spectrum to 96 kHz (images, shaped noise).

   Pass thresholds are set from the first measured unit (the DAC's own capability) with a regression margin, e.g. ±0.5 dB. These numbers are not absolute targets: a NOS R-2R DAC will not match delta-sigma figures, and that is a design choice.
4. **T4 Jitter and spur correlation.**
   - Stimuli: J-test-like (11.025 kHz at −3 dBFS plus an LSB toggle at fs/192, generated at the source rate) and silence.
   - Runs: (a) nominal pacing; (b) induced pacing perturbation at f_p = 37 Hz and 1.234 kHz; (c) induced receiver network/CPU load at 1 Hz on/off.
   - Capture with FFT ≥ 2^22 points and synchronous averaging K ≥ 256 on the perturbation period.
   - Pass: no component at f_p, its harmonics or f_tone ± f_p above the averaged noise floor in (b) and (c) relative to (a). Practically, no new spur above −150 dBc. Per the table, −150 dBc at 11 kHz corresponds to about 1 ps of sinusoidal jitter, well below any audibility threshold in the table above.
   - Also: no noise-floor modulation visible in a 100 ms-resolution spectrogram synchronised to the load pattern.
5. **T5 Wire-timing characterisation (informational, not pass/fail for audio).**
   - Hardware-timestamped inter-arrival PSD at the tap and at the receiver PHC; maximum receiver buffer excursion; resend and feedback rates.
   - Pass: buffer never below its safety margin over a 1-hour run with stress (T1 load profile).
6. **T6 Listening (optional, only after T1–T5 pass).**
   - Double-blind ABX or BS.1116 hidden reference with level matching. A sensible choice is a ≤0.1 dB match measured electrically at the speaker terminals; a common practice, not a figure from BS.1116.
   - Pre-registered n ≥ 40 trials per listener (power 0.81 for a 70 % listener), α = 0.05 one-sided, positive controls (a known small impairment, e.g. a 0.5 dB shelf or added −70 dB noise, which must be found), and a hidden reference that must be graded 5.0 or the subject is post-screened [H-itu-bs1116-3].
   - Also run a silence and high-gain check separately, as Meyer and Moran did.

## What it means for a build

- **Make the engine's output deterministic for a test mode** (seeded dither, logged seed). T1 and T2 then become hash comparisons, which are the strongest evidence there is, and need no analyser.
- **Give the receiver counters** for underrun, overrun, resend, late packets and buffer minimum/maximum, readable by the test script. Make the sender able to inject a periodic pacing perturbation; that switch is the stimulus for T4.
- **Expose a PPS or GPIO from the receiver** (the CM4 PHC SYNC pin, or a GPIO toggled per perturbation cycle) to trigger synchronous averaging of the analogue capture.
- **Capture the wire with a passive tap and a hardware-timestamping NIC** at ns precision. Do not trust host timestamps for jitter claims [H-pcap-tstamp].
- **Report every noise figure with bandwidth, weighting and detector** [H-dunn-an5]. Use a ≥192 kHz analyser so the NOS DAC's out-of-band content is visible, then report in-band figures through a 20 kHz filter.
- **Treat the J-test as a stimulus, not as proof.** The mechanism it targets (AES3 data jitter) does not exist in a chain where the DAC clock is the only audio clock. What can leak is electrical coupling; T4 measures it.
- **If anyone listens:** at least 40 trials per listener, a positive control, and level matched to ≤0.1 dB. Otherwise a "no difference" result is uninformative (power under 0.5).
