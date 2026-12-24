# Third-party measurements of HQPlayer and its competitors

**Summary.** Only one source measures HQPlayer systematically: Sautium's "HQPlayer atlas" (published 2026-11-19,
engines 6.2.3/6.3.3, every filter and modulator, digital domain, CC BY 4.0 data). Its findings that matter most are
(1) HQPlayer's design families measured as designs (corner, transition, stopband ≥ 165 dB floor, ringing), (2) the
internal names behind the menu names (sinc-M is a fixed-length sinc-Mx), and (3) a measured **rise** in idle in-band
noise for the "EC" and Gen7 modulators, opposite to the vendor's framing. Archimago (2019, HQPlayer 3.25 through an
Oppo DAC) and GoldenSound (2022, guide and M Scaler comparison) give consistent but shallower pictures. Audio Science
Review has no HQPlayer filter study that we could reach ([still to read](../still-to-read.md)). Stereophile and Hi-Fi News measure hardware
filters by type, not by depth.

Contents
1. Sautium atlas: method and what it established
2. Archimago
3. GoldenSound
4. Others (ASR, Stereophile, HFN, Purifi)
5. What is still unmeasured

---

## 1. Sautium atlas (b)

- **Method** [sautium-method]: test signals played through HQPlayer's own engine (versions 6.2.3, re-checked on
  6.3.3) and captured digitally; reference host Core i9-14900HX + RTX 4090 Laptop GPU; impulses placed by band-limited
  cross-correlation with the ideally upsampled source ("no phase type is assumed"), each segment to within 0.05 output
  samples or the play is void; rounding floors computed per signal and set against readings near them; "Nothing is
  merged into a score". Filters measured at 44.1k→705.6k (1x) and 96k→768k (Nx); modulators at DSD128/256 (and 512 for
  some) for idle noise, NTF level and stability near full scale.
- **What it established** (detail in `hqplayer-filters-catalogue.md` §3 and `hqplayer-modulators-shapers-and-pipeline.md` §3):
  - sinc-M is bit-identical to sinc-Mx at 16x; −3 dB at 21.02 kHz; sinc-L family is
    Nyquist-centred with ≈13 dB at Nyquist.
  - gauss/ext2 matching pairs share corners to within a few Hz; *-hires designs put −3 dB near 18.4 kHz.
  - Stopband of most long filters sits at or below the atlas's ≈165 dB floor (so "192–300 dB" claims are beyond
    verification by it).
  - Modulators: in-band idle noise at DSD256 rises 3–4 dB with EC (ASDM7 −166.7 → ASDM7EC −163.7 dB) and another
    7.7 dB with the Gen7 rework (→ −156.0 dB); the vendor gives no noise figure, and calls the reworks improvements.
  - HQPlayer's log names the apodizing designs ("*-xla", "*-hires", "sinc-MGa"), the basis of the "apodizing" label.
- **Limits**: digital domain only (no DAC); 165 dB floor; Laako's comments to the atlas quoted selectively
  ([still to read](../still-to-read.md)).

## 2. Archimago (b)

- **2019-02-17, HQPlayer 3.25** (Desktop, Windows, i7-3770K + GPU; Oppo UDP-205 DAC, RME ADI-2 Pro ADC)
  [archimago-hqp-2019]: impulse responses of eight filters; "sinc-M … is a strong brick wall"; poly-sinc-xtr-2s
  only for DSD; dithers: TPDF vs Gauss1 ("a little lower in noise level than TPDF"), NS5/NS9 "rather aggressive …
  rises very rapidly" above 3–5 kHz at 88.2k, as the manual says (NS5 for 8x/16x, NS9 for 4x); DSD512 with AMSDM7 512
  took ≈32 % CPU and 25 % GPU.
- **2021-07, PGGB** [archimago-pggb-2021]: tap counts of 234M, 26M, 11M seen; offline only.
- **2026-08-29, AuraEngine** [archimago-auraengine-2026]: synthetic "obstacle course" shows the hybrid-phase switch.
- **2018-01-01, "Goldilocks"** [archimago-goldilocks]: his own SoX intermediate-phase setting (`software-players-and-resamplers.md` §3).
- **MeLE mini-PC with HQPlayer Desktop 4 from Roon** (2022-02): "AVX2 needed for HQPlayer + Roon" [archimago-mele] (d).

## 3. GoldenSound (b)(d)

- **"Golden's HQPlayer Oversampling Guide"** (The Headphone Community forum) [goldensound-guide]: recommends sinc-L
  ("2 million coefficient non-apodizing") or sinc-Mx ("1 million coefficient"), sinc-L for DSD sources; LNS15 for NOS
  R2R DACs; DAC Bits ≈ SINAD/6 ("a DAC with 96dB SINAD should be set to 16 bit"); "ASDM7EC-Super" and its 512+fs
  variant "the best sounding modulators".
- **M Scaler vs HQPlayer** (2022-03-17) [goldensound-mscaler]: M Scaler >100 dB in <15 Hz transition; output Gaussian-dithered at the lower rates and noise-shaped at 16x (the article's update);
  HQPlayer LNS15 floor ≈220 dB below signal vs ≈130 dB; the author finds HQPlayer and PGGB ahead in performance. Head-Fi: "Sinc-Mx attenuates at 21khz … Sinc-L attenuates at 22.05khz" [prior-art-web].

## 4. Others

- **Audio Science Review**: thread-level HQPlayer discussion only found via search snippets in the prior-art search;
  Amir measured the M Scaler at 2x oversampling only, which GoldenSound disputes ("not the full 16x") [goldensound-mscaler
  comments]. Not reached.
- **Stereophile / Hi-Fi News**: hardware filters (see `hardware-vendors.md` §3): impulse, white-noise spectrum,
  19.1 kHz images; typically ≤ 120 dB range.
- **Purifi** (Bruno Putzeys, "DAC Filter Pre-Echo: Hidden in the Ringing", tech note for Danish Sound Day 2026) [purifi-preecho]. Method: a ≈0.25 ms Dolph–Chebyshev pulse, 140 dB down above 20 kHz, so
  it cannot excite band-edge ringing; what remains is the **paired echo** of passband ripple (Wheeler 1939): a ripple
  1 + δ·cos(2πfτ) gives copies at ±τ of size δ/2, "each echo sits at the ripple level minus 6 dB" (a). Ripple sets the
  echo level, filter length sets its time; a deeper stopband does not lower it. Measured (b): a consumer DAC's
  "Linear phase, fast" −114 dB pre-echo at 0.74 ms, its **apodizing** setting −86 dB ("28 dB more"), its minimum-phase
  setting echoes after the sound at −96/−103 dB; a current chip's sharp filter (±0.005 dB ripple) −73 dB vs another
  DAC −114 dB; NPC SM5842 (1995, ±0.00002 dB) estimated ≈−130 dB; **Roon's default SRC** (96→48 kHz, bit-exact capture)
  nothing before the sound to −160 dB, minimum-phase-like, ±0.001 dB to 18 kHz, ≈0.1 ms top-octave delay. EigenDAC's
  own filter: ±1.5·10⁻⁷ dB ripple, echoes below −160 dB, −0.1 dB at 20 kHz; "24 bits is not enough" for the
  coefficients (c). HQPlayer was not measured. Its timeline puts Pioneer Legato Link (1992) and HDCD's PMD-100 (1995)
  "a decade before apodizing". Theory belongs to `../04-phase-time-domain-apodizing/`.

## 5. Unmeasured (f)

- No independent analogue-domain test of HQPlayer's DSD output against the same DAC's own upsampling at matched level
  with a DAC that runs direct DSD (only Archimago 2019 through an Oppo).
- No paired-echo (passband-ripple) measurement of any HQPlayer filter: Purifi's probe has not been run on it; the
  atlas measured ringing, corners and stopbands, not ripple-driven pre-echo.
- No measurement of the "adaptive" filters (aclean, 2026-11) on real music with ADC aliasing.
- No blind listening test of apodizing vs non-apodizing at 44.1k with modern ADC sources (PGGB's 2026 listening claim
  and Laako's claims are both uncontrolled).
