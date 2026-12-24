# Interfaces as format limits: I2S/LVDS, USB Audio Class 2, S/PDIF and AES3, clock families, and why 705.6k/768k is the ceiling

**Summary.**
1. The two audio clock families are 22.5792 MHz (512 × 44.1k) and 24.576 MHz (512 × 48k); 705.6k and 768k are exactly 32 × 22.05k-multiples of them, so a 32-bit stereo I2S frame at 705.6/768k needs a 45.1584/49.152 MHz bit clock, which is what ESS's 64FS mode specifies for those rates [ds-es9039pro].
2. That bit clock is at the edge of DAC serial ports: TI's PCM1792A specifies a minimum BCK cycle of 20 ns (50 MHz) [ds-pcm1792a]. 1.4112/1.536 MHz with 32-bit slots needs 90.3/98.3 MHz: beyond ordinary I2S timing, hence the 768k ceiling of most receivers and chips (derivation, (e)).
3. On USB, 705.6/768k stereo and native DSD512 fit one 1024-byte isochronous transaction per microframe; 1.4112/1.536M and DoP DSD512 need a high-bandwidth endpoint (the [engineering page on USB audio](../../engineering/usb-audio-class-2.md) has the arithmetic).
4. S/PDIF and AES3 receivers stop at 192-216 kHz (TI DIX9211: "24-bit, 216-kHz Capable" [ds-dix9211]); everything above 192k reaches a DAC by USB, I2S/LVDS (often on an HDMI connector), or a proprietary link (Chord's dual BNC: up to 705.6/768k with a Chord DAC [goldensound-mscaler]).
5. The ceiling is set by the interface, not by audio: there is nothing in band to gain above 705.6/768k (`zoh-nos-mathematics.md` §9), and several per-transition error terms grow with the rate (`r2r-ladder-dacs.md` §4).

## Contents
1. Clock families and the integer ratios
2. I2S and its LVDS-over-HDMI variant
3. USB Audio Class 2: packet arithmetic, DSD native and DoP
4. S/PDIF and AES3
5. Bit-perfect paths: what breaks them
6. Pointers

---

## 1. Clock families
Every rate in the 44.1 family divides 22.5792 MHz × 2^k and every rate in the 48 family divides 24.576 MHz × 2^k:

| Rate | ÷ from 45.1584 / 49.152 MHz | 32-bit stereo I2S BCK (64 fs) | DSD equivalent |
|---|---|---|---|
| 44.1k / 48k | 1024 | 2.8224 / 3.072 MHz | DSD64 = 64 × 44.1k |
| 176.4k / 192k | 256 | 11.29 / 12.29 MHz | |
| 352.8k / 384k | 128 | 22.58 / 24.58 MHz | DoP of DSD128 = 352.8k frames |
| **705.6k / 768k** | **64** | **45.16 / 49.15 MHz** | DoP of DSD256 = 705.6k frames |
| 1.4112M / 1.536M | 32 | 90.3 / 98.3 MHz | DoP of DSD512 |

(computed here). ESS's ES9039PRO: "64FS mode is for 705.6/768kHz with 45.1584/49.152MHz or 352.8/384kHz with
22.5792/24.576MHz" [ds-es9039pro]. AKM's AK4497 at Hex speed takes MCLK = 16-64 fs [ds-ak4497]. A DAC whose master clock
is 45.1584/49.152 MHz can run 705.6/768k with BCK = MCLK and no PLL, which is the cleanest clocking arrangement; 1.4112M
needs either a 90 MHz master or BCK = 2 × MCLK.

## 2. I2S and LVDS over HDMI
I2S carries BCK, LRCK (word clock) and DATA, plus usually MCLK; the receiving chip latches DATA on a BCK edge with
setup/hold of a few ns (PCM1792A external-filter port: BCK cycle ≥ 20 ns, high and low ≥ 7 ns, setup and hold ≥ 5 ns
[ds-pcm1792a, Fig. 42]). At 49.152 MHz the bit period is 20.3 ns: exactly the PCM1792A limit. Over a cable, single-ended
CMOS I2S degrades fast; the audiophile "I2S over HDMI connector" carries the I2S lines as differential (LVDS) pairs on
an HDMI connector and is not HDMI data. The PS Audio layout is the common reference (GoldenSound on a Rockna source: "two HDMI LVDS I2S
ports (using the PS audio pin layout)" [goldensound-wdnet]); other layouts exist (the "Gustard"
polarity), so the pin map is a per-device setting. The [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md) has PS Audio's manual quote and the open point
that the pinout document itself was not read; it was not read here either. DSD is carried on the same pins with the data lines redefined (DSD L/R on DATA/LRCK, DSD
bit clock on BCK; PCM1792A's DSD mapping is one documented example [ds-pcm1792a]).

## 3. USB Audio Class 2
The packet arithmetic (bytes per microframe for every rate, the Linux 1.5× packet-size rule, DoP and native-DSD frame
rates, feedback values) is in the [engineering page on USB audio](../../engineering/usb-audio-class-2.md) and is not repeated here. Its conclusions, used
below: 705.6/768k stereo 32-bit (712/776 B per microframe at most) and native DSD512 (705.6 B) fit one 1024-byte
isochronous transaction; 1.4112/1.536M stereo and DoP DSD512 need a high-bandwidth endpoint (two transactions per
microframe) whatever the packing.

So 705.6/768k PCM and DSD512 native are the largest formats that fit the simplest isochronous endpoint; that, and the
I2S clock above, is why "768k / DSD512" is the common ceiling of USB receivers (judgement, (f)). Stereophile found the
Holo May's USB input accepting "24-bit integer data sampled at all rates from 44.1kHz to an extraordinary 1536kHz"
[stereophile-may], so some receivers do implement high-bandwidth endpoints. The project's own chain already carries
705.6/768k to the Gustard R26 over the Holo Red's internal USB audio chip and over the C19's I2S-HDMI; 1.4112/1.536M would need a high-bandwidth isochronous endpoint on the
USB path and a 90-98 MHz bit clock on the I2S path, neither of which is documented for those boards (open; for the USB
host side of a Pi see the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md)).

## 4. S/PDIF and AES3
Both send 32-bit subframes, two per frame, biphase-mark coded, so the line rate is 128·fs bits/s: 24.576 Mbit/s at
192 kHz, a biphase cell of about 20 ns (derivation from the frame format, (e); the frame format is standard, IEC 60958 /
AES3, not re-read here). Receivers recover the clock from the data; their PLL bandwidth sets how much line jitter passes.
Typical receiver limits are 192-216 kHz (TI DIX9211 [ds-dix9211]); DAC inputs reviewed here: Holo May AES/EBU, S/PDIF and
TosLink to 192 kHz; Tambaqui likewise [stereophile-may; stereophile-tambaqui]. The J-test is an AES3 data-pattern test
(the [engineering page on measurement](../../engineering/measurement-method.md)); for USB-async or network-fed DACs its mechanism does not apply.

## 5. Bit-perfect paths: what breaks them
For our samples to be the analog output (the premise of external oversampling into a NOS ladder), every stage between
our sender and the ladder must be bit-transparent at the chosen rate:
- host software volume or mixing; OS resamplers (the [engineering page on the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md) for ALSA);
- the DAC's own DSP: an ASRC (ESS in non-synchronous mode [ds-es9038q2m]), digital volume, internal oversampling that
  cannot be switched off (Denafrips: linear interpolation in "NOS" [goldensound-ares2; goldensound-tplus]), level offsets
  (M Scaler −2.781 dB even in passthrough [goldensound-mscaler]);
- word-length truncation in the receiver (24-bit receivers take the top 24 bits of a 32-bit slot).
A test that settles it: play a known pseudo-random sequence and capture the DAC's digital input where possible, or, for the
ladder itself, the major-carry lock-in measurement of `r2r-ladder-dacs.md` §5 (a DAC that alters codes shows inconsistent
carry steps).

## 6. Pointers
USB asynchronous feedback, ALSA bit-perfect settings, CM4 USB controllers and I2S-over-HDMI pinouts: the engineering pages on [USB audio](../../engineering/usb-audio-class-2.md), [ALSA](../../engineering/alsa-bit-perfect.md)
and [the CM4 and NOS DACs](../../engineering/raspberry-pi-and-nos-dac.md). Clocking and network transport: the engineering pages on [clocking](../../engineering/clocking-models.md) and [transport](../../engineering/network-transport.md).
