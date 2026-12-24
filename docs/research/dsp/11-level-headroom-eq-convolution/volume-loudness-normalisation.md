# Volume and loudness normalisation: what digital attenuation costs at 24 bits, ReplayGain 2, R128, Spotify, and where the DAC's own volume fits

**Summary.** At a 24-bit, 705.6 kHz output the quantiser is not what digital volume costs: flat TPDF puts −157 dBFS
(re peak; −154 re a full-scale sine) into the audio band, 22-30 dB under the best DAC chips' analogue floors (dsp-06,
dsp-08). Digital attenuation therefore lowers the music against the DAC's own analogue floor, dB for dB, and the
noise heard in the room is fixed by the analogue gain after the DAC, not by the volume setting: gain staging, not
"bits lost", is the real question. ReplayGain 2 (−18 LUFS) and its clip prevention use the *sample* peak and so let
intersample overs through; Spotify caps positive gain by the true peak with 1 dB to spare; EBU R128 specifies
−1 dBTP. The library measurements of what each policy leaves over full scale are in `intersample-peaks-measured.md`
§6. Extends the engineering notes Part C §9.1-9.3 (gain laws, steps, ramps), which this doc does not repeat.

## Contents
1. What digital attenuation costs at 24 bits and 705.6 kHz
2. Gain staging: digital volume, analogue volume, DAC-internal and DAC-reference volume
3. Where in the chain to scale
4. Loudness normalisation: how loudness is measured, ReplayGain 2, EBU R128, streaming services, what listeners prefer
5. Track or album gain, and clipping prevention done right
6. DSD volume (pointer)
7. Recommendations and open questions

---

## 1. What digital attenuation costs (a, e)

Floors in the 20 Hz-20 kHz band, flat TPDF at the stated word length and rate (derivation: total error power
LSB²/4, i.e. 0.5 LSB RMS, spread evenly over 0…fs/2; LSB = 2^−(b−1) of full-scale peak):

| word length, rate | total floor (dBFS re peak) | in 20 kHz at 44.1k | in 20 kHz at 705.6k |
|---|---|---|---|
| 24 bit | −144.5 | −144.9 | **−157.0** |
| 20 bit | −120.4 | −120.8 | −132.9 |
| 16 bit | −96.3 | −96.7 | −108.8 |

(+3.0 dB to all figures when expressed re a full-scale sine's RMS, the convention of dsp-06's "−154 dBFS".) DAC floors
for comparison: best delta-sigma chips −127 to −132 dB re full scale, PCM1704 −112, a mid-class ladder ~−96 dB SINAD
(dsp-06 README item 8; dsp-08 README item 10). Consequences:

- At 24 bits the quantiser sits 22-30 dB under the DAC, so **a digital attenuation of V dB lowers signal-to-noise by
  V dB against the DAC floor, not against the quantiser**: with a 127 dB DAC, −20 dB of volume leaves 107 dB, −40 dB
  leaves 87 dB (below the 16-bit format's ~93-98 dB) (e, arithmetic).
- The "bits lost" count (−6.02 dB per bit) is the right unit only when the quantiser is the floor (16-bit output, or a
  20-bit ladder fed 20 bits). With a noise-shaped 20-bit word into an R-2R ladder (dsp-06 item 9) attenuation lowers
  the signal towards a floor that is the ladder's own.
- Dither at 24 bits after the volume stage is still required for correctness (no truncation distortion; dsp-06), but
  its level is irrelevant to audibility.

## 2. Gain staging and the kinds of volume (a, c, f)

- **In acoustic terms** the noise reaching the listener is the DAC floor times the analogue gain after the DAC; the
  digital volume does not move it. With 0 dBFS → 110 dB SPL peak (a typical loud system), a 127 dB DAC floor sits at
  −17 dB SPL whatever the volume setting (arithmetic). So digital volume is transparent as long as the analogue gain is
  set so that normal listening uses the top 20-30 dB of the digital range (f). An amplifier with far too much gain
  forces deep digital attenuation and is the case where analogue volume wins.
- **Analogue volume after the DAC** (a potentiometer, a resistor ladder, a PGA) attenuates the DAC floor along with the
  signal down to the floor of the volume stage itself; it adds channel mismatch, its own noise and distortion, and
  for relay ladders, switching transients (f). ESS's own presentation makes the case with a 16-bit simulation: at −35 dB
  a digital control on a 16-bit word leaves 63.2 dB SNR, an analogue one 91.8 dB [ess-volume-2011, slides 8 and 12] (c). It
  concludes that analogue controls "easily outperform digital, unless the digital control has access to the data path of
  the DAC", and that even then a well-designed analogue control wins "if they have a lower noise floor than the DAC
  itself", which ESS puts at −135 dB [ess-volume-2011, slides 16-17] (c).
- **What that argument does and does not say about a player** (e, arithmetic): the 16-bit penalty is the output word's,
  not digital volume's. A player that scales in double and sends 24 bits has its quantiser at −144.5 dBFS over the whole
  band and −157 dBFS in 20 kHz at 705.6k (§1), i.e. 10 to 22 dB under ESS's own −135 dB figure, so it behaves like the
  "internal" case. The remaining difference between digital and analogue volume is the DAC's analogue floor alone.
- **DAC-internal digital volume:** ES9038PRO has a per-channel attenuator "from 0 dB to −127 dB in 0.5 dB steps" that
  "will ramp softly … each 0.5 dB step can take as many as 64 intermediate steps", a 32-bit master trim that sets the
  0 dB reference, and an optional +18 dB channel gain after which "the output will be clipped if [it] results in larger
  than full scale output" [es9038pro-ds, "Volume Control", "Master Trim"] (c). It runs on the chip's 32-bit path before its modulator, so it is
  no worse than a 24-bit digital volume upstream, and no better against the chip's analogue floor. A player that sends
  24-bit PCM to an ESS chip and uses the chip's volume gains nothing measurable over doing the same in double (e,
  arithmetic from §1); it avoids nothing either. Note the ESS interpolator's own headroom is not specified
  (intersample-peaks-measured §5). AKM's AK4499 is the same in kind: per channel, 0 to −127 dB in 0.5 dB steps, changed "in
  soft transition", 4,080/fs per step by default [ak4499-ds §9.7] (c), i.e. 93 ms per 0.5 dB step at 44.1k and 5.8 ms at
  705.6k (e): the ramp speed follows the input rate, so the same register setting glides 16× faster when we upsample.
- **DAC-reference (multiplying) volume:** in a multiplying DAC the output is reference × code, so scaling the reference
  voltage scales the signal and the code-proportional errors together, leaving the output stage's noise fixed (a).
  This keeps the full code range in use (no digital attenuation). Unlike digital volume it also scales down the ladder's
  code-proportional errors and the reference's own noise, but not the noise of what follows the ladder (a, f). A product
  that does it: Metrum Acoustics' Adagio "changes the reference voltage of the R2R ladders instead of attenuating the audio
  signal", with "no potentiometer and no buffer in the signal path" [metrum-adagio] (c). No measurement of its noise against
  volume setting was found; the limits to expect are the ladder's glitch energy and switch charge injection, which do not
  scale with the reference (f).

## 3. Where in the chain to scale (a, f)

In double precision a constant gain commutes with every linear stage, so placement only matters for: (i) **ramps**,
which a source-rate placement band-limits through the upsampler (PAPER §9.3, §9.9); (ii) **stages that are not linear**:
the limiter, clip, quantiser, and any nonlinear user effect must see the final level, so volume goes before them;
(iii) **floating-point headroom**: none is needed in double inside the chain (overs above 1.0 are carried exactly);
(iv) **fixed-point or float32 engines** (BruteFIR in 32-bit, CamillaDSP's f32 option, a DSP chip), where an EQ boost
before the volume can overflow an integer path or lose precision in float32 at low f₀/fs
(`iir-eq-design-and-numerics.md` §3). The order with per-track gain and the limiter is in `chain-order.md`.

## 4. Loudness normalisation

### 4.0 How loudness is measured, and at which rate (a, e)

BS.1770 loudness is mean power after a two-stage "K" filter (a +4 dB shelf above ~1.7 kHz for the head, and a second-order high-pass at 38 Hz), summed over channels with the
surrounds at +1.5 dB and the LFE left out: L = −0.691 + 10·log₁₀ Σ Gᵢzᵢ [bs1770-5 Annex 1]. Integrated loudness averages 400 ms blocks (75 % overlap)
through two gates: blocks under −70 LUFS are dropped, then blocks more than 10 LU under the average of the rest. The gates make a track with long quiet
passages read as loud as its loud parts.

The standard prints the filter's coefficients for 48 kHz only and asks for the same response at other rates. Computed here (`scripts/exam_kweight_rate.py`, pink noise): the
filter redesigned from its analogue parameters is within 0.005 dB at 44.1k and 0.05 dB up to 705.6k. The 48k coefficients used unchanged give
+0.09 LU at 44.1k, which nobody would notice, but −0.9 LU at 96k, −2.0 at 192k and −4.7 at 705.6k: a hi-res album scanned that way is played too loud. Loudness is
a property of the recording, so scan at the file's own rate, before any upsampling.

### 4.1 The schemes (c)

| scheme | reference | measure | peak used for clip prevention | album mode | clip prevention |
|---|---|---|---|---|---|
| ReplayGain 2 | −18 LUFS (chosen to match RG1, which was calibrated to pink noise 14 dB below a full-scale sine RMS) | BS.1770 integrated | **sample peak** ("1.0 represents digital full scale"; decoded lossy may exceed 1.0) | yes (tracks concatenated) | either a limiter "just below digital full scale" or reduced gain: scale = min(10^((RG+pre)/20), 1/peak) [rg2-spec] |
| EBU R128 (broadcast) | −23.0 LUFS | BS.1770 | true peak, max −1 dBTP in production (−2 dBTP ahead of MPEG-1 Layer II or AC-3) | programme | by production: the 1 dB allows for the ~0.5 dB under-read of a 4× meter [ebu-r128; ebu-tech3343 §11.2.3] |
| EBU R128 s2 (streaming) | send at −23.0 with metadata; else −20 to −16 LUFS | BS.1770 | true peak | album (loudest track) metadata recommended for music | **in the device**: "True-peak Limiting … should be performed in the device" when the target is raised above −23 [ebu-r128s2, items e-k] |
| Spotify | −14 LUFS ("Normal"); "Loud" −11, "Quiet" −19 | "according to the ITU 1770 standard" | **true peak**: positive gain only while TP stays ≤ −1 dB ("If a track loudness level is −20 dB LUFS, and its True Peak maximum is −5 dB FS, we only lift the track up to −16 dB LUFS") | yes, when an album is played in order | "Loud" ignores the TP and uses "a limiter … set to engage at −1 dB (sample values), with a 5 ms attack time and a 100 ms decay time" [spotify-loudness] |
| AES TD1008 (2021, streaming recommendation) | distribution loudness −16 LUFS for music (−18 for speech and assorted content); with album (loudest-track) normalisation the loudest track may sit at −14 LUFS and the stream averages ~−16 | BS.1770 | true peak, at most −1 dBTP at the input of a lossy codec | album (loudest track) is the recommended default, in shuffle play too | not its subject [aes-td1008, §1-4 and the album rules read] |

Notes:
- ReplayGain's pre-amp lets the user raise the overall level; with pre-amp +6 dB and RG's sample-peak clip
  prevention, the library here shows how far TP-based prevention changes the result (measured doc §6).
- The specification's peak field is the decoded sample peak, so a lossless track mastered to 0 dBFS sample peak with
  +1.5 dB intersample peaks gets a "safe" gain of 0 dB and still overloads the reconstruction filter (a).
- Roon levels to −23 LUFS and reduces a positive gain that would clip, using the true peak from its own analysis [roon-guide] (c): the one player read here,
  besides Spotify, that does this right. The foobar2000 component True Peak Scanner writes true peaks into the ReplayGain peak field if told to [foo-truepeak] (c).
- Spotify's "Loud" limiter detects sample values, not true peaks, at the source rate: it does not catch intersample
  overs either (a, from its stated design).

### 4.2 Track or album: the one large study (b)

Grimm (Utrecht, 2017; with TIDAL's database of 4.2 million albums) is the evidence behind "album mode by default" [grimm-2017]:

- 87 % of albums have a loudest track above −14 LUFS; the peak of the distribution moved from about −14 LUFS before 2000 to −8 LUFS after.
- Only 2 % of albums have all tracks equally loud; in 72 % the softest track is within 6 LU of the loudest.
- In a blind test with 38 listeners on **shuffled** playlists of albums with large (7-10 LU) differences, **71 % preferred album normalisation**; another 9 % said they would
  never accept track normalisation, which gives his "80 %".
- He advises aligning the *loudest track* of the album, not its average: −14 LUFS for mobile use, −18 to −20 in a living room.

So album gain is the better default even for shuffle, against the ReplayGain text's advice. The loudest-track method also gives the album one gain, which is what the
true-peak guard needs.

## 5. Track or album gain, and clipping prevention done right (f, a)

- **Album gain** keeps intentional level differences inside an album. The RG2 text and Spotify use track gain for shuffles and playlists
  [rg2-spec; spotify-loudness]; the only blind test found prefers album gain there too (§4.2).
- **Clip prevention should use the ideal true peak** of the track (or album) under the playback filter: gain =
  min(RG + pre-amp, −margin − TP_ideal). The scan for loudness and for the true peak is one pass (our scanner does both
  at ~68× real time; measured doc §1). For a linear-phase upsampler the margin can be 0.1 dB (theory doc §6.2); for
  minimum-phase filters or any EQ boost or phase-changing correction, the TP should be computed through those stages,
  or a margin set: ~2.5 dB for a minimum-phase upsampling filter, the maximum gain for an EQ; a crossover or room correction
  has no safe simple margin (theory doc §6.3; `convolution-and-correction.md` §5).
- **Storage:** RG2 tags hold a sample peak; a true-peak value needs either a non-standard use of the peak tag (a
  reader cannot tell which kind was written) or a separate tag, or the player's own database (HQPlayer 5.8.0's library analysis stores true peak
  and loudness, dsp-09 §11) (c).

### 5.1 Loudness compensation tied to the volume (a, c)

A different thing from normalisation: hearing loses sensitivity to bass (and somewhat to treble) as level falls, so a
player can raise both as the volume goes down. CamillaDSP's `Loudness` filter, "the same as the one implemented by the
RME ADI-2 DAC FS", is two shelves (below 70 Hz, above 3.5 kHz) whose boost grows linearly from 0 at a user-set reference
level to its full value (10 dB by default) 20 dB below it [camilladsp-readme]; HQPlayer lists "adaptive loudness" in its
matrix (dsp-09 §10). Two level points for our chain (f): the boost only acts when the volume is already down, so with a
reference level at or below −10 dB the boost never exceeds the attenuation already applied and costs no headroom, provided
the two are one gain structure; if the volume control is *after* the filter (an amplifier's), the boost clips, which
CamillaDSP handles by cutting the midband instead. As minimum-phase shelves they also move peaks
(`intersample-peaks-theory.md` §6.3).

## 6. DSD volume (pointer)

Nothing can be done to a 1-bit stream without remodulating it; volume on DSD sources means DSD → (internal PCM or
multibit) → volume → remodulation, or leaving it to the DAC chip's DSD volume path where one exists (dsp-07
`dsd-format-and-processing.md` §5). HQPlayer's DirectSDM fixes the volume at −3 dBFS (dsp-09 §7).

## 7. Recommendations and open questions

Recommendations (f):
1. One volume stage, in double, ahead of the limiter and quantiser (PAPER §9.9), combined with the per-track or
   per-album true-peak gain into one multiplier per ramp segment.
2. Loudness normalisation optional, RG2-compatible reference (−18 LUFS) with album mode default, and clip prevention
   by **ideal true peak**, never by the RG sample peak.
3. Advise gain staging so normal listening is at −5 to −25 dB digital; above −40 dB a 127 dB DAC is at 16-bit-class SNR.
4. Leave the DAC's internal volume at 0 dB (bypassed or at its master trim), except for DSD paths where the chip does it.

Open:
1. Whether HQPlayer's volume uses the true peak from its 5.8.0 library analysis automatically (not documented).
2. Which taggers write a true peak into the RG peak tag (not surveyed); a reader cannot tell which kind was written.
