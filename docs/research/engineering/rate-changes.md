# Rate changes and DAC re-clocking

## What is established

**Which changes force a re-clock.** In a chain that upsamples to the top rate, the output is 705.6 kHz for the 44.1 kHz family and 768 kHz
for the 48 kHz family. A change within a family (44.1 → 88.2 → 176.4) changes only the interpolation ratio L; the
DAC keeps its clock (only the filter set and segment change). A change across families changes the DAC rate and the
USB interface's clock source, which requires a stop, a clock change and a re-lock (inference from the chain design;
the facts below are about the devices).

**What a UAC2 device and Linux do at a rate change.** snd-usb-audio sets the UAC2 clock with SET_CUR and checks the
clock source's validity control; for some devices validity stays false for a long time after a change: "These devices
take more than 2 seconds to switch sample rate or clock source. During this period the clock validity request returns
false", so the driver polls up to 50 × 100 ms [I-kernel-usb-clock]. The driver exposes per-device quirk flags such as
`ctl_msg_delay` (20 ms per control message), `iface_delay` (50 ms per interface setup), `iface_skip_close` ("Don't
close interface during setting sample rate"), `always_set_rate` and `swap_rates` (device applies 44.1k requests to the
48k family) [I-kdoc-alsa-config]. Rate switching on real UAC2 hardware therefore takes tens of ms to seconds and is
device specific; it must be measured on the interface in use.

**What a DAC chip does when its clocks change** (example of a common integrated DAC, not a NOS R-2R DAC): TI
PCM510xA — if LRCK vs system clock moves by more than ±5 SCK, "internal operation ... is initialized within one sample
period and analog outputs are forced to the bipolar zero level until resynchronization"; on clock error it "switch[es]
to an internal oscillator ... attenuating the data from the last known value", then hard-mutes; its soft mute is
−1 dB per sample over 104 samples (≈ 2.2 ms at 48 kHz); after power-on "Analog output will begin ramping after valid
data has been passing through the device for the given group delay" [I-ti-pcm5102a]. A discrete NOS R-2R DAC fed by
I2S has no such logic unless its controller (FPGA/MCU) implements it: anything that is not bit-perfect zero during the
clock switch reaches the output directly.

**Intersample peaks.** ITU-R BS.1770-5 Annex 2 estimates true peak with ≥ 4× oversampling (48 → 192 kHz), after a
12.04 dB pre-attenuation so the oversampled signal cannot clip inside the meter, "since the true-peak value may occur
between samples" [I-bs1770]. EBU R128 limits programme true peak to −1 dBTP [I-ebu-r128]. An upsampler to 705.6/768 kHz
*is* a true-peak reconstruction: its output exceeds 0 dBFS whenever the source has intersample overs.

## Formulas

```
ideal-reconstruction worst case for |x[n]| <= 1:  sup_t sum_n |sinc(t - n)|  diverges (~ (2/pi) ln K for K taps)
classic example: x[n] = sign(cos(pi n / 2 + pi/4)) (fs/4 at 45 deg, all samples at 0 dBFS) -> peak sqrt(2) = +3.01 dB
```

## Numbers

- fs/4 tone at 45° with every sample at full scale reconstructs to 1.4142 (+3.01 dB).
- Worst-case (adversarial, sign-matched) gain of a Kaiser(β=14) windowed-sinc interpolator, L=16, by taps per phase K
 K=64 → +8.44 dB; K=256 → +10.96 dB; K=2048 → +13.73 dB; K=32768 → +16.42 dB.
  Long filters make the *theoretical* bound larger, not smaller. Real music overs of a few dB are what is usually
  reported; no primary measurement of a typical figure was found.
- Soft-mute reference: 104 samples at 1 dB/sample = 2.36 ms at 44.1 kHz, 0.27 ms at 384 kHz.

## What it means for a build

- Sequence for a cross-family change (inference; every number to be measured on your own system): drain the old segment's
  filter tail → apply a short raised-cosine fade to digital zero if the track did not already end in silence (5-10 ms)
  → send a guard of exact digital zero → receiver stops the ALSA stream, sets the new rate, waits for clock validity,
  then streams a guard of digital zero (≥ the interface's measured settle time) → new segment starts from a zero (or
  primed) filter state, fade-in only if the new track starts loud. Within-family changes need no DAC action, only a
  filter switch at an exact sample boundary (flush/prime as in [gapless playback](gapless-playback.md)), so they can be gapless.
- Keep the whole DSP in floating point through the upsampler and apply volume, ReplayGain and the limiter **at the
  output rate, before the 24-bit noise shaper**: that is the only place that sees intersample overs. Reserve
  headroom (≥ 3 dB typical) or limit there; never clip in the quantizer.
- Make the quantizer saturate symmetrically and count clips per track (log them; they are a defect report).
