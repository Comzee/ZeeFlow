# Network-to-I2S DDCs with no USB in the path (survey)

Which digital-to-digital converters and network transports have **no USB anywhere between the Ethernet input and the reclocked digital output**? The path would run from the network processor over I2S, TDM or
an FPGA bus to the reclocker and out as I2S, AES or S/PDIF. It matters because many streamers are a small computer joined to the audio board by an internal USB link, with USB's 125 µs rhythm and the USB stack's
interrupts inside. This is a web survey of late 2026; nothing here was bought or tested.

**Rule used:** a product counts only if a source shows the network processor handing audio to the reclocker over I2S or
an FPGA bus. Where the maker does not say how the network chip reaches the clock or the FPGA, the row says unknown; many
of those may well qualify.

## Summary
- The realistic route to 705.6k/768k PCM from the network, I2S over HDMI out and no USB stage is **a Pi or CM4 with Ian Canada's FifoPi Q7 III and HdmiPi Pro III**, running a receiver of your own.
  The stock Pi kernel caps its I2S at 384k. The cap can be patched, but whether the Pi's I2S hardware runs cleanly at 768k is untested.

## Products

| Product | No USB in the path? (source) | Outputs (I2S over HDMI?) | Max PCM | Network input | Clock | Price, status |
|---|---|---|---|---|---|---|
| **Ian Canada FifoPi Q7 III + HdmiPi Pro III** on a Pi or CM4 (DIY) | **Yes.** The Pi's own I2S goes into a 64 Mb FIFO and is reclocked from the board's crystals ([FifoPi Q7](https://iancanada.ca/products/1d-fifopi-q7-flagship-i2s-dsd-dop-fifo-with-isolator-re-clocker-and-low-phase-noise-xos)) | I2S over HDMI with "configurable HDMI format switches" for DACs other than PS Audio ([HdmiPi Pro](https://iancanada.ca/products/17b-hdmipi-pro-flagship-hdmi-transport-interface)); U.FL outputs | The boards claim 768k (HdmiPi up to 1536k); **the Pi kernel's I2S driver has `rate_max = 384000`** ([rpi-6.12 `bcm2835-i2s.c`:777](https://github.com/raspberrypi/linux/blob/rpi-6.12.y/sound/soc/bcm/bcm2835-i2s.c)), so 768k needs a kernel patch, and a forum user reports hitting exactly that ([Roon forum](https://community.roonlabs.com/t/hqp-naa-raspberry-pi/6140?page=20)) | Whatever runs on the Pi | The FifoPi's crystals master the output (FemtoMck 90/98 option); external clock through SinePi | $269 (with the 90/98 MHz crystals) + $139 + the Pi; on sale |
| **Pi2AES 2.0** | Yes. The Pi's I2S goes to a WM8804 running from its own clocks, not its PLL ([pi2design](https://www.pi2design.com/pi2aes-118599-822269.html)) | AES, coax, I2S over HDMI with a **Gustard or PS Audio pinout** | **192k** ([manual](http://www.pi2design.com/uploads/4/8/5/3/48531975/pi2aes_hw_ref_manual_p3_4.pdf)) | Software on the Pi | NDK NZ2520SDA crystals | Sold ($449-549 as a finished streamer) |
| **Allo DigiOne Signature** | Yes. The Pi's I2S goes to a WM8805 reclocker ([darko.audio](https://darko.audio/2018/11/a-short-film-about-the-allo-digione-signature/)) | Coax/BNC | 192k | Software on the Pi | Local crystal | Not checked |
| **Matrix Element S** | **Unknown.** NXP i.MX6Q CPU plus an FPGA that "coordinates the clocks"; the CPU-to-FPGA link is not stated ([Matrix](https://www.matrix-digi.com/product/90/element_S)) | I2S over HDMI (4 pinouts, 2 MCLK modes); AES, coax, optical to 192k | 768k on I2S | Roon Ready, DLNA; no NAA | Dual Accusilicon crystals | $1,499 |
| **Eversolo T8** | **Probably USB inside.** A retailer: ARM CPU plus "XMOS multi-core USB audio processor manages high-rate PCM and DSD transport" ([Upscale Audio](https://upscaleaudio.com/products/eversolo-t8-streaming-transport)) | I2S over HDMI (8 modes), AES, coax, optical | 768k ([Forte](https://forte-distribution.com/product/eversolo-t8-streaming-transport)) | Not stated | "Femtosecond" clock | $1,380 |
| **Gustard R26's own Ethernet input** | **Unknown.** A teardown shows a SigmaStar SSD202D network board beside the FPGA; the link between them is not shown ([ASR teardown](https://www.audiosciencereview.com/forum/index.php?threads/gustard-r26-teardown.58230/)) | (inside the DAC) | Listed with USB at 768k | Roon, UPnP, AirPlay; no NAA | K2 module | Part of the DAC |
| **Soulnote Z-3 / Sforzato DST-Lepus** | Unknown | **ZERO LINK only** (proprietary; the Z-3 also has USB out) ([Soulnote](https://www.soulnote.audio/soulnote-en/series-3/z-3), [Frieve](https://audioreview.frieve.com/products/en/sforzato-dst-lepus/)) | 768k | A proprietary LAN protocol | The DAC's clock is the master; OCXO on the SFP network port | about $2.8k (Lepus); works only with their own DACs |
| **dCS Network Bridge** | "FPGA-based design"; the network-to-FPGA link is not published ([dCS](https://dcsaudio.com/legacy-components/network-bridge)) | 2x AES (Dual AES) | 384k | Roon, UPnP | Auto-clocking, word clock | Discontinued (legacy) |
| **Lumin U2X** | Unknown | AES, coax, optical, isolated USB | 768k **on USB only**; AES/coax 192k ([Lumin](https://www.luminmusic.com/lumin-u2x.html)) | Roon | **10 MHz in/out** | Sold |
| **Pro audio over IP** (Merging Anubis, Focusrite RedNet) | Built for this (network to FPGA) | AES and analogue | Ravenna 384k (Anubis Premium); **Dante 192k** ([Merging](https://www.merging.com/uploads/assets/Installers/Firmware/MERGING+ANUBIS%20Dante%20Appendix_September_30th_2024.pdf), [RedNet D16R](https://www.getdante.com/product/focusrite-rednet-d16r/)) | AES67 / Ravenna / Dante | Network PTP clock or word clock | None reach 705.6k |

## Observations
- **Commonly misreported:**
  - A streamer's 768k figure often applies to its USB output only (Lumin U2X, Eversolo's USB out).
  - "FPGA inside" (Matrix, dCS) says nothing about how the network chip reaches the FPGA.
- **The R26's I2S pinout:** Gustard's source pinout is DATA 1/3, BCLK 4/6, LRCK 7/9, MCLK 10/12, plus a DSD flag
  signal. It comes from the manual of the R30, a newer Gustard DAC ([PDF](https://download.shenzhenaudio.com/download/68c8d4fb04713.pdf)),
  not confirmed in an R26 manual. Pi2AES, Matrix, Eversolo and Ian Canada all offer a Gustard or configurable pinout.
- **Thin evidence:** no teardown or maker statement settles the internal links of the Matrix Element S, the R26's
  network board, the Soulnote Z-3, Auralic or Aurender; Auralic and Aurender were not researched in depth.

## What it means for a build

- **The FifoPi route** ([fifopi receiver build](fifopi-receiver-build.md)) needs a kernel with the I2S drivers and the 384k cap in `bcm2835-i2s.c` lifted. To check first: whether the Pi's I2S block runs 768k cleanly
  (bit clock 49.152 MHz at 64 bits per frame), and the pinout against the DAC itself.
- **Clock drift comes back in another form.** I2S has no feedback channel like USB's, and no account was found of how the FifoPi handles the Pi's clock drifting against its crystals over a long play. The FIFO's fill level
  would have to trim the Pi's I2S clock.
