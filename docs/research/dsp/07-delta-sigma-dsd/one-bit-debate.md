# The one-bit debate (2001-2004) and where it stands now

**Summary.** Lipshitz and Vanderkooy (2001) argued that a 1-bit modulator cannot be fully dithered without overload,
so distortion, limit cycles and noise modulation can never be removed entirely, and that multi-bit PCM at the same or
half the data rate beats DSD "on every count". Philips (Nuijten, Reefman, Janssen) answered that DSD can be dithered
well enough to leave no audible artefacts below 100 kHz and that look-ahead modulators remove the remaining
issues; Angus that overload can be controlled so that high dither levels work. Lipshitz and Vanderkooy's follow-ups
explained the errors rather than giving ground: they reject Angus's claim that a loop dithers itself, trace distortion to a sweeping idle tone and a saturating quantiser, and conclude
that as much dither as possible should always be used. Both sides were right about different things: the 1-bit
stream is not linear in the strict sense (our simulations reproduce LV's residuals), but its errors can be put
150-300 dB down, far below any DAC or ear. For a software modulator the debate's lesson is practical: dither as much
as stability allows, measure noise modulation and idle tones, or move the linear work into a multi-level stage.

## Contents
1. Lipshitz and Vanderkooy 2001: the argument and the numbers
2. The answers
3. The follow-ups
4. Later practitioners
5. Our reproduction and what it settles
6. Status: settled, contested, open

---

## 1. Lipshitz and Vanderkooy, AES 110, 2001, preprint 5395 [LV01, read in full pp. 1-8]

- **Claim.** A properly TPDF-dithered quantiser is linear (error independent of signal, constant noise PSD) only
  if its levels cover the input plus 2 LSB of dither; a 1-bit quantiser in a high-order loop then runs "in
  constant overload, and probably unstable"; so only partial dither is possible, and "the remaining nonlinearity
  is unfixable no matter how much negative feedback … is applied". "The 1-bit sigma-delta system is in principle
  imperfectible, while there is no theoretical limit to how far the multi-bit sigma-delta converter can be
  improved."
- **Evidence** (simulations of their 7th-order "Lip7ZP" shaper with zeros at DC, 4, 12, 20 kHz): with full TPDF
  the quantiser uses up to ±4 LSB (8 levels); the maximum RPDF dither without 1-bit overload is 0.17 Δ p-p;
  undithered zero input locks into a limit cycle; with a full-scale 22.05 kHz tone the noise floor rises 10 dB
  over the audio band (undithered), 2 dB with 0.17 Δ RPDF; the third harmonic is only 32 dB below the
  fundamental and falls only 2 dB with maximum dither; 65 536 synchronous averages expose distortion products that
  plain power averaging hides.
- **Information argument.** A 1-bit output has constant total power, +9 dB re 0 dB DSD (0 dB = peak ∆/4), "so the
  signal component of the output must come at the expense of the remainder", hence correlated noise; DSD needs
  more than 115 dB of noise shaping for a 120 dB floor.
- **Alternatives at the same or half the data rate** (via the Gerzon-Craven theorem, the [engineering page on noise shaping](../../engineering/noise-shaping.md)):
  (a) 16-bit, 4 × 44.1 kHz: 123 dB to 40 kHz with 48 dB of shaping (total noise -72 dBFS), or 123 dB to 20 kHz
  with 32 dB (total -86 dBFS); (b) 16-bit, 2×: 120 dB to 20 kHz with 48 dB of shaping, flat to 40 kHz;
  (c) 8-bit, 4×: 120 dB to 20 kHz with 96 dB of shaping, total noise -19 dBFS, flat to 80 kHz, fully TPDF-dithered;
  they built (c) with a 12th-order filter: 120.4 dB in 20 kHz, dither using about 70 of the 256 levels. They conclude that at half the
  data rate it outperforms DSD on every count.
- **Side points.** DSD's ultrasonic noise can make amplifiers and loudspeakers produce in-band distortion; some
  perceived SACD differences may be such effects.

## 2. The answers

- **Before the debate: Dunn and Sandler, JAES 44(4), 1996 [DS96, read in part].** With loop filters re-optimised
  for dithered operation, RPDF dither of peak 0.2-0.4 (orders 5-2) removed idle tones from DC sweeps and held noise
  modulation under 1 dB, at a 4-5 dB SNR penalty, "close to the SNR penalty paid for dithering a PCM quantiser
  (4.8 dB)"; they conclude "dither of sufficient amplitude can completely linearise sigma-delta modulation". LV01's
  synchronous-averaging test is exactly what would separate "no visible artefact" from "linear"; the two papers
  measure different things.

- **Nuijten and Reefman, "Why Direct Stream Digital is the best choice as a digital audio format", AES 110 (2001),
  preprint 5396 [NR01, read in full, reference list cut short].** "Properly dithered" is defined there as: no visible non-linear artefact between 0 and 100 kHz. It is not LV01's sense, and the paper says it leaves the theory aside. The evidence is one 7th-order loop (70 kHz corner)
  with rectangular dither whose average size equals that of the quantiser's input: harmonics and DC tones vanish from the spectrum, in-band noise stays within 0.3 dB from silence up, SNR falls from 126.5 to 123 dB and the maximum input only from −3.8 to −3.9 dB. Tones near fs/2 and
  fs/4 remain, and no coherent averaging is mentioned, which is the test LV01 say exposes the rest. They also concede that converters had returned to several bits (less jitter sensitivity) and that processing belongs in a multi-bit format at a high rate;
  DSD is defended as the most *economical* delivery format. The claims that hearing needs 0 to 300 kHz, or a rate of 350 kHz, rest on contested work and are theirs, not ours.
  The two camps thus did not contradict each other on facts: one shows that the residue is invisible in a normal spectrum, the other that it is not zero.
- **Reefman and Janssen, "One-bit audio: an overview" (JAES 52(3), March 2004, pp. 166-189 [RJ04, read in full except the reference list]; the earlier Philips version of 2003-10-31 [RJ03] has the same figures).** The Philips side's fullest written answer. They concede the point of principle ("theoretically,
  these devices are not perfectable in a mathematical sense as PCM is") and argue that in practice the residue is
  harmlessly low and that time-domain linearisation ("time dispersion", Hawksford) linearises even a first-order
  SDM, so SDMs are "mathematically perfectable, only different from the way PCM is". Their numbers: TPDF cannot
  linearise a 1-bit quantiser (it spans one step); RPDF of half-width 0.8 linearised their 3rd-order loop at a
  12 dB SNR cost (94 → 82 dB) and cut the stable DC input from 0.84 to 0.55; half-width 0.5 left the loop
  partly unlinearised (HF components return) at 88 dB and 0.69. They also note the Gerzon-Craven theorem "does
  not hold in its published form" for 1-bit loops, since signal plus noise power is constant. Their preferred
  fix is not dither but **pre-correction** (below, and the stability doc §6).
- **Angus.** Asked how TPDF-dithered PCM can be called "perfect" when every quantisation degrades (Stereophile
  summary); in AES 117 (2004), preprint 6296: clarifies where overload actually occurs in 1-bit SDMs, compares
  overload-control methods, presents a new way to apply high levels of dither (flip the sign of a dither sample that would overload), and finds that bi-level dither
  works at a lower peak than rectangular; concludes dither can be made high enough to work in 1-bit systems
  [Ang04, read in full; figures in the stability doc §6]. Angus is uneasy about signal-dependent dither, because the noise then changes with the signal. The 2001 paper "Achieving effective dither in the Super Audio CD format" [Ang01, read in full] states the argument behind this: a sigma-delta loop needs triangular dither of twice its *effective in-band* step, which is far smaller than the 1-bit step, because the error is fed back. The evidence is limited: a first-order loop at an oversampling of 4
  against 5-level PCM, compared by eye on transfer curves, without spectra and without a high-order loop. It does not answer Lipshitz and Vanderkooy's point, which is about the quantiser itself.
- **Janssen and Reefman's look-ahead work** (2002-2010) is the practical answer: look-ahead raises the stable
  input range (66 % → 88 %) and lowers distortion and noise modulation, and the SA-CD cost function removes noise
  modulation [J10 ch. 11-13]. With an efficient trellis (8 paths, order N ≥ 16) all harmonics of a -6 dB 1 kHz
  tone fall below -150 dB at DSD64 [J10 §8.5, fig. 8.10].

## 3. The follow-ups (Vanderkooy and Lipshitz, "Towards a better understanding of 1-bit sigma-delta modulators")

- **Part 1**, AES 110 (2001), preprint 5398 [VL01a, read in full]: the exact frequency of the idle tone; the 328-sample limit cycle; an aggressive undithered loop has a lower third harmonic than a mild dithered one, but a stronger idle tone; 84 % of the output power of their 7th-order loop is
  incoherent, 99 % from 10th order up. Conclusion: artefacts can be made small, "but they can never be eliminated in a 1-bit modulator".
- **Part 2**, AES 111 (2001), 5477: extends to three-level (1.5-bit) modulators; their idle tones and spectral
  structure can be predicted; asks whether internal noise dithers them; compares minimum-phase with
  non-minimum-phase ("chaotic") designs; traces distortion to a sweeping idle tone and a saturating quantiser;
  maximum possible dither should always be used [LV02a, read in full]. Three-level loops put the idle tone in the audio band but take more signal and dither.
- **Part 3**, AES 112 (2002), 5620: an undithered 1-bit modulator's "self-dithering" holds only in a quasi-DC
  sense; the "average gain plus additive noise" model misleads about nonlinearity but remains useful for
  stability; subharmonic tones in some undithered designs; idle tones of 2-level and 3-level modulators differ, but with each at its own largest signal and dither the two are about equal
  [VL02, read in full]. They add that for many purposes a 1-bit loop's performance "may be more than good enough". Numbers and our checks: stability doc §5-6.

## 4. Later practitioners (category (c)/(d))

- **Grimm Audio** ("The DSD myth"): native 1-bit DSD64 with true 1-bit A/D and D/A "can sound stunning" and a
  1-bit 64fs chain can be "totally transparent" in their listening tests; but almost all DSD has been through
  multi-bit stages, "1 bit modulators are plagued by unavoidable 'idle-tones' and vast amounts of noise above the
  audio band", and the conversion to 1 bit "is no lossless process"; recommends recording at 2, 4 or 8 fs 24-bit
  PCM unless the chain stays analog to a native DSD A/D [Grimm].
- **Weiss** (2014): "If the SACD was conceived today, it would use a 6 bit format"; processing DSD requires PCM;
  "PCM from like 88.2 kHz/24 bit up, is definitively better than DSD" [Weiss].
- **DXD** (352.8 kHz, 24-bit PCM, named by Philips for DSD editing) is the industry's working resolution for DSD
  production (Grimm: "Philips chose 8 fs 24 bit (later baptized 'DXD')").
- **Archimago** (2021-2022): DSD "can sound very good because the science works"; recommends DSD128+ for less
  aggressive shaping; notes that DSD is "high feedback"
  [Arch21; Arch22].
- **HQPlayer's designer** offers both kinds of modulator and says of the 1-bit ones that they are "fully dithered, all errors are way below -300 dB", which a 1-bit quantiser cannot be in LV01's sense,
  and of the 8-bit hybrid multi-level type that it is "also fully dithered" (`hqplayer-modulators.md` §2).

## 5. Our reproduction and what it settles (computed here)

- LV01's qualitative results reproduce (`scripts/exp3_lv01.py`; stability doc §5-6): Lip7ZP's zeros and `H∞` 1.40;
  an undithered zero-input limit cycle (their 328-sample cycle exactly, once the filter is built from the printed sections; `exam13_aes.cpp`); full TPDF drives
  the quantiser to ±5 levels; noise modulation 8.0 dB undithered vs their 10 dB, 0.4 dB with 0.17 Δ RPDF vs 2 dB.
- On a 7th-order `H∞ = 1.5` loop: undithered idle tones +24-26 dB above local noise at 1e-4 to 1e-3 DC, 6 dB noise
  modulation; ±0.15 RPDF removes both at 6.5 dB idle-noise cost and lowers MSA (stability doc §5-6).
- Size of the residuals: the same loops reach 120-160 dB SNR at DSD64 and 190-300 dB at DSD256+ (theory doc §4).
  The nonlinear residue LV showed (third harmonic -32 dB with a full-scale 22 kHz tone in a DSD64 loop) concerns
  the worst case of a full-scale tone at the band edge.

So: LV's theorem-level claim (a 1-bit quantiser cannot be made exactly linear by dither) stands and nobody
refuted it; the practical claim ("unsuitable for high-quality applications") depends on how far below audibility
the residue lies, which at DSD128+ with modern modulators is very far. What would settle the remaining practical
question: noise modulation and distortion of a state-of-the-art 1-bit modulator at DSD256 under worst-case signals
(full-scale tones near 20 kHz, two-tone IMD, low-level signals with DC), measured in software against a 140 dB
audibility bound. That is one of our proposed experiments (`own-modulator-path.md`).

## 6. Status

- **Settled**: a 1-bit quantiser cannot be fully TPDF-dithered without overload (LV01; Angus does not dispute the
  overload, he controls it); partial dither reduces but does not remove noise modulation and tones; DSD's
  data rate is information-theoretically wasteful compared with multi-bit PCM (LV01 example (c)).
- **Contested**: whether the residue matters (Philips/Angus vs LV); whether DSD64 ultrasonic noise causes audible
  amplifier IMD in real systems (plausible mechanism, no controlled study in what we read).
- **Open**: a quantitative worst-case bound on 1-bit modulator nonlinearity at DSD256+ (look-ahead or not); whether
  multi-level-to-1-bit structures achieve the linearity of their multi-level stage. In our simulation one does, to −197 dB at DSD1024 (`word-placement.md` §6);
  HQPlayer's AHM has no outside measurement.
