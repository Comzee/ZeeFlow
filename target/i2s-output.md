# I2S output

I2S is the three-wire connection that DAC chips themselves use. A Raspberry Pi has it on its pin header. You want this page if you use a
DAC board on the header, or a DAC with an "I2S" input in the shape of an HDMI socket, or an S/PDIF board fed by I2S.

| Wire | Also called | Carries |
| --- | --- | --- |
| Bit clock | BCLK, BCK, SCK | one tick per bit: 64 per frame here, so 3.072 MHz at 48 kHz |
| Word clock | LRCK, WS, FS | left or right; one cycle per frame |
| Data | SD, DOUT | the samples |
| Master clock | MCLK | a faster clock some DACs want. **The Pi does not provide one** |

Unlike USB there is no feedback, no error check and no handshake. The clock travels with the data, so **who makes the clock** is the
question that counts.

## Who makes the clock

| | The Pi is master | The DAC board is master | The Pi is master into a reclocker |
| --- | --- | --- | --- |
| **Clock made by** | the Pi's divider or PLL | two oscillators on the board, one per rate family | the reclocker's own oscillators |
| **Examples** | simple PCM5102 boards; UpStars Audio C19 (measured by us) | boards with their own oscillators, such as the HiFiBerry DAC2 Pro | Ian Canada FifoPi |
| **For** | no oscillators needed on the board | fixed oscillators, one per rate family; nothing to tune | the Pi's clock no longer times the conversion |
| **Against** | edges up to 1.33 ns off on a Pi 4 (below) | the Pi must follow; needs its overlay | a FIFO between two clocks slowly fills or drains: read the maker's notes for long sessions |

If you buy a board for this, choose one that is **clock master**: its oscillators run at the audio rate, without the divider's jitter described next.

### The Pi 4's clock, in numbers

The Pi 3 and 4 make the bit clock by dividing a fast clock (750 MHz on the Pi 4). The ratio is rarely whole, so the divider alternates
between two neighbours: for 48 kHz, between 244 and 245. Each edge may then sit up to 1.33 ns off. That is jitter from arithmetic, far
more than from a crystal, and why reclockers exist. The average is also slightly fast for the 44.1 kHz family, because the ratio has
only 12 fraction bits:

| Rate | Error of the average | | Rate | Error of the average |
| --- | --- | --- | --- | --- |
| 44.1 kHz | +0.37 ppm | | 48 kHz | +0.03 ppm |
| 88.2 kHz | +1.29 ppm | | 96 kHz | +0.03 ppm |
| 176.4, 352.8, 705.6 kHz | +3.13 ppm | | 192, 384, 768 kHz | +0.03 ppm |

(Computed, and read back from the clock driver on a CM4. Playback measured against the board's own clock: +3.13 ppm at 352.8 kHz, 0.00 at
384 kHz. The crystal's own error comes on top.)

**What does +3 ppm do?** A 1 kHz tone becomes 1,000.003 Hz, less than a crystal's own tolerance. It matters only to a device that reclocks
with a fixed clock and no way to follow: it would drop or repeat a frame about once a second at 352.8 kHz. We tested one carrier
board and DAC by setting the clock 370 and then 1,770 ppm off on purpose. Playback went on without clicks and every error counter stayed 0: that chain follows the Pi. One can steer the average to exactly 0 ppm by switching between two divider values; we built that, it
worked, and we left it off because this chain gains nothing from it. Both are in our module: `exact_clock=1`, and
`clk_test_steps` for [the test](driver/DESIGN.md#the-deliberate-offset).

**The Pi 5** is different: its RP1 chip has a PLL for audio alone, which the driver sets for each rate family
([the change](https://github.com/raspberrypi/linux/pull/5999)). On paper that removes the divider problem. We have not measured one.

## Pins

Raspberry Pi header, all models with 40 pins
([Raspberry Pi's I2S paper](https://pip-assets.raspberrypi.com/categories/1259-audio-camera-and-display/documents/RP-009699-WP-1-Using%20the%20I2S%20peripherals%20on%20Raspberry%20Pi%20SBCs.pdf)):

| Signal | GPIO | Header pin |
| --- | --- | --- |
| Bit clock | 18 | 12 |
| Word clock | 19 | 35 |
| Data out | 21 | 40 |
| Data in (not needed) | 20 | 38 |
| Ground | | 6, 9, 14, 20, 25, 30, 34, 39 |

Keep wires under about 10 cm, with a ground beside the bit clock. The levels are 3.3 V.

**I2S over HDMI is not HDMI, and has no standard.** Makers use the socket and cable for four pairs of LVDS signals (two wires, opposite
polarity). A common layout, known as the PS Audio one (check your DAC's manual):

| HDMI pins | Signal |
| --- | --- |
| 1 / 3 | data |
| 4 / 6 | bit clock |
| 7 / 9 | word clock |
| 10 / 12 | master clock (often unused) |

Other makers swap the polarity of a pair, the order, or the pins that say "this is DSD". So source and DAC must be set to the same layout,
with a switch or menu on one of them. **Never plug such an output into a television or a computer's HDMI port.** Wrong layout gives no
lock, swapped channels, or noise: try each mode with the amplifier off. A plain Pi header needs a converter board (3.3 V to LVDS)
for this.

## Set it up with ALSA

`Status: written from documentation, not yet tried. Our own I2S target uses the module below instead of ALSA.`

In `/boot/firmware/config.txt`:

```ini
dtparam=audio=off
dtoverlay=vc4-kms-v3d,noaudio
dtoverlay=hifiberry-dacplus-pro
```

The last line names your board. An *overlay* tells the kernel which chip hangs on the pins:

| Board | Overlay |
| --- | --- |
| HiFiBerry DAC2 Pro and DAC+ Pro (board is master) | `hifiberry-dacplus-pro` |
| HiFiBerry Digi2 Pro (S/PDIF, board is master) | `hifiberry-digi-pro` |
| Raspberry Pi DAC Pro | `rpi-dacpro` |
| Simple board without settings, Pi is master | `i2s-dac` or `hifiberry-dac` |
| Simple board that makes its own clock | `i2s-master-dac` |
| Carriers that ask for "I-Sabre Q2M" | `i-sabre-q2m` |

The full list with options is the [overlay README](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/arch/arm/boot/dts/overlays/README).
Reboot; `aplay -l` shows the card. From here everything in [usb-output.md](usb-output.md#set-up-alsa) holds: `hw:` device, big buffer, no mixer.
Many boards appear in ALSA with a volume control in the DAC chip: set it once with `alsamixer`, amplifier off.

**How often ALSA wakes the processor here:** once per period. With 100 ms periods that is 10 interrupts a second, against about 1,000 on USB. So a module of your own has far fewer interrupts to remove here than on USB.

## Rates

| Path | Highest |
| --- | --- |
| Pi 3, Pi 4 with the stock driver | 384 kHz ([`rate_max`](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/sound/soc/bcm/bcm2835-i2s.c)) |
| Pi 4 hardware, with our own module | 768 kHz: played without an underrun on one CM4 carrier board |
| Pi 5 with the stock 6.18 driver | it offers up to 768 kHz; not tried by us |
| A particular board | often 192 kHz: read its data sheet |
| S/PDIF, coax | 192 kHz as a rule; optical often only 96 kHz |

705.6 and 768 kHz mean a bit clock of 45 to 49 MHz. The chip's data sheet allows 25 MHz for this kind of divided clock
([BCM2711, section 5.4](https://datasheets.raspberrypi.com/bcm2711/bcm2711-peripherals.pdf)). It worked for us; that is one board, not a promise.

## Clicks when the clock stops

When playback stops, the driver normally stops the clocks. The DAC loses its lock, and when the clocks return it relocks: a click, and
perhaps a missing first second. We heard exactly this. Ways out:

- a DAC board that is its own clock master, or a reclocker with a "continuous clock" setting;
- a player that keeps the device open and sends silence (in MPD try `always_on "yes"` with `close_on_pause "no"`, and check that your DAC
  really stays locked);
- with our module, `idle_clocks=1`: after a stop, clocks and DMA run on with silence, and the next track joins. It costs no
  interrupt and no wake-up. A change of rate family still restarts the clocks.

## Without ALSA

On a CM4 we drive the port with a small kernel module: a DMA ring that needs no interrupt at all, topped up ten times a second. Its
design is in [timed-release.md](timed-release.md#the-i2s-variant), its code in [`target/driver`](driver/README.md) (build it with
`--backend i2s`, for a kernel without the Pi's own I2S and DMA drivers). It needs `dtparam=i2s=on` and **no** overlay, since two drivers cannot share the
port.

Measured on the UpStars Audio C19 (CM4), whole board: 163 interrupts a second at 352.8 kHz, 198 at 768 kHz, of which 29 on the audio core. No
underrun.

## Ask your LLM

> Read `target/i2s-output.md`. My board is [name, link to its data sheet]. Is it clock master or slave? Which overlay, which rates, and which
> of the clock warnings on this page apply to it?

> My DAC's I2S input has this pinout: [table from the manual]. My source sends this one: [table]. Compare them pair by pair, including
> polarity, and tell me which switch setting makes them agree, or that none does.
