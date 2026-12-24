# ReplayGain and EBU R128 metadata

## What is established

**ReplayGain 2.0** (Hydrogenaudio wiki proposal, read from a Wayback snapshot) [I-rg2]:
- Loudness per ITU-R BS.1770 (K-weighting, gating); reference **−18 LUFS** "to maintain backwards compatibility with
  RG1". Gain `RG = Lr − L` (Lr = −18 LUFS).
- Four values: track gain, track peak, album gain, album peak. FLAC stores them as Vorbis comments
  `REPLAYGAIN_TRACK_GAIN`, `REPLAYGAIN_TRACK_PEAK`, `REPLAYGAIN_ALBUM_GAIN`, `REPLAYGAIN_ALBUM_PEAK`. Gain format
  `[-]a.bb dB`; peak format `c.dddddd`, 1.000000 = full scale. Players should tolerate a leading '+', more/fewer
  digits, leading zeros/spaces, missing/odd "dB" suffix, and any key capitalisation; other malformations → ignore.
- De-facto extensions (Picard, loudgain): `REPLAYGAIN_TRACK_RANGE`, `REPLAYGAIN_ALBUM_RANGE` (LRA),
  `REPLAYGAIN_REFERENCE_LOUDNESS` (`[-]a.bb LUFS`).
- Peak: for PCM files "the maximum absolute sample value" (a *sample* peak, not a true peak).
- Player: track or album mode (fall back to whichever exists; neither → unity or an average); a user pre-amp
  (default 0 dB) is added; clipping prevention by limiting **or** by reduced gain:
  `scale = min(10^((RG + G_preamp)/20), 1/peak)`; if no peak tag, assume 1.0.
- "it is possible to send the digital signal to the DAC without level correction, and to place an attenuator in the
  analogue signal path" (hardware alternative).

**EBU R128** (v5, R 128-2023): normalise Programme Loudness to **−23.0 LUFS** (±1.0 LU where unattainable; ±0.2 LU
measurement tolerance), **maximum true peak −1 dBTP** (tolerance ±0.3 dB), measured per BS.1770 [I-ebu-r128].

**R128 tags.** In Ogg Opus, `R128_TRACK_GAIN` / `R128_ALBUM_GAIN` are Q7.8 fixed-point dB (integer −32768..32767,
≤ 6 characters) relative to −23 LUFS (the EBU R128 reference), applied in addition to the header output gain; RFC 7845
says Opus files SHOULD NOT also carry REPLAYGAIN_* tags [I-rfc7845]. The RG2 page notes loudgain writes R128 keys for
Opus. FLAC has no R128_* definition; FLAC uses REPLAYGAIN_* [I-rg2].

## Formulas

```
RG_track = -18 - L_track(LUFS)        RG_album = -18 - L_album(LUFS)  (album = all tracks concatenated)
linear = 10^(dB/20)
scale  = min(10^((RG + preamp)/20), 1 / peak)          (reduced-gain clipping prevention)
R128 gain (dB) = RG2 gain (dB) - 5   for the same audio  (references -23 vs -18 LUFS)
Opus R128 tag value v (Q7.8):  gain_dB = v / 256         (step 1/256 dB = 0.0039 dB)
```

## Numbers

| RG | preamp | peak | scale | applied |
|---|---|---|---|---|
| −8.50 dB | 0 | 0.98 | 0.375837 | −8.500 dB |
| +6.20 dB | 0 | 0.71 | 1.408451 | +2.975 dB (peak-limited) |
| −2.00 dB | 0 | 1.12 | 0.794328 | −2.000 dB |

Opus example `R128_TRACK_GAIN=-573` = −2.2383 dB.

## What it means for a build

- Fold ReplayGain into the digital volume as one gain term (dB sum: user volume + RG + pre-amp), applied through the
  same ramp, at the output rate before the limiter and noise shaper ([rate changes](rate-changes.md)). Changing RG at a gapless track join must be
  ramped (or album mode used), otherwise the join steps in level.
- The RG peak tag is a sample peak; after upsampling the true peak can be higher ([headroom](headroom-and-true-peak.md)), so "reduced gain" from the tag
  does not guarantee no overs: keep the limiter or compute the true peak at load.
- Parse tags leniently per RG2 (case-insensitive keys, optional '+', optional/odd "dB").
- Since the volume is digital and ahead of a 24-bit noise-shaped requantizer, attenuation by RG costs nothing in
  resolution at practical levels (the requantizer's noise floor is fixed); positive RG needs headroom.
