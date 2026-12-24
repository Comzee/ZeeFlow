# FifoPi receiver build: parts, assembly and R26 settings (guide)

Status: written from documentation, not yet tried.

A receiver with **no USB in the path**: a Raspberry Pi feeds its own I2S into Ian Canada's FifoPi Q7 III (a FIFO buffer and reclocker with its own crystals), and the HdmiPi Pro III
puts the reclocked I2S on an HDMI connector for a DAC such as the Gustard R26. How it compares with other products: [network to i2s survey](network-to-i2s-survey.md). Prices and links for the
Ian Canada parts were checked in December 2026; the Pi pages are linked without a confirmed price.

Sources for the assembly and settings: the [FifoPi Q7 III manual](https://github.com/iancanada/DocumentDownload/blob/master/FifoPi/FifoPiQ7III/FifoPiQ7IIIManual.pdf)
and the [HdmiPi Pro manual](https://github.com/iancanada/DocumentDownload/blob/master/HDMIpi/HdmiPiPro/HdmiPiProManual.pdf)
(Pro, II and III).

## Parts

| Part | Variant | Price (USD) | Link |
|---|---|---|---|
| FifoPi Q7 III | **#1E**: FemtoMck 90.3168 / 98.304 MHz crystals fitted (the only crystal pair that reaches 705.6k/768k; 45/49 stops at 352.8k/384k) | $269 | [FifoPi Q7 III #1E](https://iancanada.ca/products/1d-fifopi-q7-flagship-i2s-dsd-dop-fifo-with-isolator-re-clocker-and-low-phase-noise-xos?variant=52509051781420) |
| HdmiPi Pro III | #17B, one variant | $139 | [HdmiPi Pro III](https://iancanada.ca/products/17b-hdmipi-pro-flagship-hdmi-transport-interface) |
| PurePi II (clean power for the clock side) | #48B, ultracapacitors and battery holders fitted | $99 | [PurePi II](https://iancanada.ca/products/48b-purepi-ii-5v-3-3v-ultracapacitor-lifepo4-battery-power-supply-combo-with-ultracapacitors-battery-holders-pre-installed-86-00) |
| Standoffs, 13 mm | #12A, M2.5, set of 4; buy **2 sets** (both levels, as the CM5 guide does) | $2.90 each | [Standoff sets](https://iancanada.ca/products/standoff-screw-sets?variant=47560582463788) |
| Raspberry Pi | **Pi 4 Model B, 4 GB** (recommended, see below) or Pi 5, 4 GB | reseller price | [Pi 4 B](https://www.raspberrypi.com/products/raspberry-pi-4-model-b/) (not checked), [Pi 5](https://www.raspberrypi.com/products/raspberry-pi-5/) |

About $510 plus the Pi. Notes:
- The FifoPi URL still says "1d" (the old 45/49 variant); the `variant=` number selects #1E. The manual numbers the
  variants differently from the store (it calls 90/98 "#1F"): order by the store's #1E.
- **Pi 4 B or Pi 5:** the I2S pins (12, 35, 40) are the same on both, and the FifoPi manual says only "Raspberry Pi". The two chips use different I2S drivers (see "Open" below). Ian Canada's own guide uses a CM5.

**Optional**
- MonitorPi, a display for changing the FifoPi's settings (otherwise jumper S1): [#49A, $49](https://iancanada.ca/products/49a-monitorpi-raspberrypi-oled-audio-display-analyzer)
  or [MonitorPi Pro #49B, $76](https://iancanada.ca/products/49b-monitorpi-pro-integrated-control-center-and-signal-analyzer).
- Battery power instead of the PurePi II: [LifePO4 Mini 3.3V #42A, $56](https://iancanada.ca/products/lifepo4-mini-3-3v-or-6-6v-battery-power-supply?variant=47553675133228)
  plus [UcConditioner Pro 3.3V #26C, $117](https://iancanada.ca/products/ucconditionermkii-5v-or-3-3v?variant=48151024075052).
- SinePi, only to feed an external sine clock: [#36A, $69](https://iancanada.ca/products/sinepi-external-sine-clock-adapter-for-fifopi?variant=47560821604652)
  (finished with an Omron relay, [#37A, $115](https://iancanada.ca/products/sinepi-external-sine-clock-adapter-for-fifopi?variant=47560821637420)).
- Not needed with #1E (already fitted): FemtoMck [90.3168 MHz](https://iancanada.ca/products/femtomck-ultra-low-jitter-audio-clocks?variant=52562478629164)
  and [98.304 MHz](https://iancanada.ca/products/femtomck-ultra-low-jitter-audio-clocks?variant=52562478760236), $45 each.

**The CM5 route** (Ian Canada's [build guide](https://iancanada.ca/blogs/news/raspberrypi-cm5-based-streamer-dac-project-diy-guide)):
[StationPi CM5 #35E, $159](https://iancanada.ca/products/stationpicm5-six-in-one-multifunction-cm5-audio-base-adapter?variant=52611375923500)
and a [Compute Module 5](https://www.raspberrypi.com/products/compute-module-5/) (from $67.50; the guide: 4 GB, no
Wi-Fi, eMMC unless booting from NVMe). The [CM5 IO Board](https://www.raspberrypi.com/products/compute-module-5-io-board/)
is also listed; how the guide uses it beside the StationPi was not settled. A finished
[CM5 reclocking DDC with I2S-over-HDMI out, #99D, $860](https://iancanada.ca/products/stationpi-cm5-streamer-ddc-streamer-and-dac-kit)
(CM5 optional) saves the assembly.

## Assembly
1. **Stack:** the Pi at the bottom; the FifoPi's J1 on the Pi's 40-pin header; the HdmiPi Pro on the FifoPi's
   **isolated** header J7. **13 mm standoffs under the HdmiPi**: the manual warns 11 mm there can short and destroy the
   board. (J2 is the FifoPi's non-isolated header, for a MonitorPi.)
2. **Master clock:** the supplied U.FL cable from FifoPi J6 to HdmiPi J4 (the Pro III also has J9 underneath for a
   2-inch cable).
3. **DSD and mute:** the 3-pin SH1.0 cable from FifoPi J16 to HdmiPi J8.
4. **Power:**
   - The FifoPi's clean (clock) side: its own **fast-start 3.3 V, at least 200 mA** at J5 (about 100 mA typical).
     Slow soft-start linear supplies can miss its start-up timing.
   - The Pi: 5 V, 2 A, through the FifoPi's J3 or the Pi's own USB-C.
   - The HdmiPi takes 3.3 V from the FifoPi's clean side by default, or from its own J3.
5. **Crystals:** two sockets, one per family (44.1k and 48k), detected automatically.

## Settings for the Gustard R26
- **HdmiPi switch S1:** SW1 OFF, SW2 ON, SW3 ON, SW4 OFF (the manual's R26 entry). That gives Gustard's layout: data+
  on pin 1, bit clock+ on 4, LR clock+ on 7, MCLK on 10/12; DSD flag on pin 15, mute on 16. The switches flip polarity
  within each pair; they do not move signals to other pins.
- **On the R26:** PCM NOS ON, DSD Direct ON, phase invert off.
- Native DSD plays left/right swapped on the R26 (the manual suggests DoP pass-through); PCM is unaffected.
- **FifoPi delay:** 0.1-1 s (default 0.2 s; the manual suggests 0.5 s), held constant across rates. "Continuous
  clock" mode plays silence between tracks. Only LOCK and EMPTY LEDs show the FIFO's state.

## Open before it can play 705.6k/768k
- **Kernel parts.** A small kernel of your own needs ASoC (`CONFIG_SND_SOC`), the `bcm2835-i2s` driver, a machine driver and a device-tree overlay for the FifoPi.
- **The I2S driver caps at 384k.** `bcm2835-i2s.c` (Pi 4 / CM4) has `rate_max = 384000`; `dwc-i2s.c` (Pi 5 / CM5)
  sets `SNDRV_PCM_RATE_8000_384000` (rpi-6.12.y). It needs a patch for 705.6k/768k, and
  whether the Pi's I2S block runs 768k cleanly (bit clock 49.152 MHz at 64 bits per frame) is untested.
- **Clock drift.** The Pi is always the I2S master into the FIFO and the FifoPi plays out on its own crystals, so the
  FIFO slowly fills or drains. The manual gives no fill-level signal and does not say what happens on overflow or
  underflow. Estimate (not from the manual): at 1 s delay and 50 ppm, the 0.5 s margin lasts about 2.8 h of unbroken
  playback. A receiver that pulls at the pace of the Pi's I2S clock does not fix this; trimming that clock by a measured offset, or finding a fill signal, would. First bench test: long
  continuous playback, watching the EMPTY LED and listening for a resync.
- **The FifoPi Ma** ($99) is the only Ian Canada board that clocks the Pi from its crystals (the closed-loop way),
  but it has no FIFO, needs a Linux driver and stops at 384k.
