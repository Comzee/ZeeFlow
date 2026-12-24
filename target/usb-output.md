# USB output

How a target feeds a USB DAC, how to set ALSA (Linux's sound system) so that nothing changes the samples, and what goes wrong. For any
Linux target, not only a Raspberry Pi.

## How it works

High-rate DACs use **USB Audio Class 2** (UAC2) at 480 Mbit/s, "high speed". Linux has the driver built in: `snd-usb-audio`. No vendor
driver is needed.

- **Microframes.** The bus runs in slots of 125 µs, 8,000 a second. The DAC gets one packet in each.
- **Isochronous.** Audio packets have a reserved place in every slot, but are **never repeated**. A packet that is damaged or missed is
  gone: a click. (Network audio over TCP is the opposite: late, but complete.)
- **Asynchronous.** The DAC's own oscillator is the clock. Through a second, small channel, the **feedback endpoint**, it reports how
  many frames it consumes per slot. The computer adds frames up accordingly: at 44.1 kHz most packets hold 5 or 6.

So the target cannot make the DAC's clock better or worse by sending more evenly. It must only keep the DAC's small buffer from
running empty. We watched one DAC's feedback for a minute: it read 17.2 ppm below nominal, steady to about 0.1 ppm from one second to
the next, and did not react when we deliberately sent 1 ms of audio too much. It reports its clock, not how full its buffer is.

### Packet sizes

| Rate | Frames per packet | Bytes at 32 bit, stereo (most) | Stream |
| --- | --- | --- | --- |
| 44.1 kHz | 5 or 6 | 48 | 0.35 MB/s |
| 96 kHz | 11 to 13 | 104 | 0.77 MB/s |
| 192 kHz | 23 to 25 | 200 | 1.5 MB/s |
| 384 kHz | 47 to 49 | 392 | 3.1 MB/s |
| 705.6 kHz | 88 or 89 | 712 | 5.6 MB/s |
| 768 kHz | 95 to 97 | 776 | 6.1 MB/s |

One packet can hold 1,024 bytes, so 768 kHz fits with room. 1,411 and 1,536 kHz need several transactions per slot; check DAC and
computer first.

### Bit depth

Most high-rate DACs take 32-bit words, `S32_LE`, and use the upper 24 bits. A 24-bit sample goes in the top with zeros below; a
16-bit one likewise. That is padding, not conversion: nothing is lost. A few DACs want packed 24-bit, `S24_3LE`.

## Set up ALSA

`Status: written from documentation and the driver's source, not yet tried on a stock distribution`

**1. See what the DAC takes:**

```sh
aplay -l                          # "card 1: DAC [...]": the name is DAC
cat /proc/asound/DAC/stream0      # Format, Rates, Endpoint "(ASYNC)", Data packet interval: 125 us
```

**2. Use the `hw:` device, by name:** `hw:CARD=DAC,DEV=0`. This one plays the samples as they are or refuses. `plughw:` and `default` convert
silently: wrong for bit-perfect playback.

| Program | Settings |
| --- | --- |
| aplay | `-D hw:CARD=DAC,DEV=0 --disable-resample` |
| MPD | `device "hw:CARD=DAC,DEV=0"`, `auto_resample "no"`, `auto_format "no"`, `auto_channels "no"`, `mixer_type "none"` |
| your own | open `hw:...`, set `snd_pcm_hw_params_set_rate_resample(pcm, params, 0)`, write `S32_LE` |

Make sure that no desktop sound server (PipeWire, PulseAudio) holds the DAC. Raspberry Pi OS Lite and Debian servers have none.

**3. Buffer and period.** The *buffer* is the ring ALSA keeps; the *period* is how much is played between two wake-ups of the player.

| | Suggested | Limit of the driver | Effect |
| --- | --- | --- | --- |
| Buffer | 500 ms | 2 s | how long the player may be late before a click |
| Period | 100 ms | 1 s | how often the player wakes: 10 times a second |

A longer period means fewer wake-ups, a bigger buffer more time for a late player. A small buffer only helps where delay matters, such as games and instruments.

**What these settings do not change.** With a feedback DAC, `snd-usb-audio` gives the USB controller at most one feedback interval per
transfer, usually 1 ms, and at most 12 transfers. Whatever the buffer, the hardware is then only about 12 ms ahead, and the processor
is interrupted about 1,000 times a second for audio, and again for the feedback (the two may coincide). That is how the driver is
written ([`endpoint.c`](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/sound/usb/endpoint.c),
[`card.h`](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/sound/usb/card.h)), not a figure we measured with it. It works well. If you
want fewer, that is what [timed release](timed-release.md) is for; its code is in [`target/driver`](driver/README.md).

**4. Volume.** Many DACs offer a volume control over USB; `alsamixer -c DAC` shows it. For bit-perfect output it belongs at 0 dB. **Before you
raise it, turn the amplifier down.**

## Check that it is bit-perfect

While music plays:

```sh
cat /proc/asound/DAC/pcm0p/sub0/hw_params     # format, rate, period_size, buffer_size
cat /proc/asound/DAC/stream0                  # Status: Running, "Momentary freq", "Feedback Format"
```

1. `rate:` equals the rate that the host sends (44100 for an untouched CD track), and the DAC's display agrees.
2. `format:` is `S32_LE` or `S24_3LE`. `S16_LE` is right only for 16-bit material.
3. `Momentary freq` is within about 100 ppm of the rate and hardly moves.
4. **The strong test: DoP** (below). Play a DSD file as DoP: if the DAC's display says *DSD*, every bit arrived. One changed bit in the
   markers and it would show PCM. No measuring gear needed, but the volume must be down: a failed test is noise.

Clicks: look at the player's log for *underrun* or *xrun*, and at `dmesg` for USB resets.

## DSD

DSD is a 1-bit stream at 2.8 MHz (DSD64) and multiples. Two ways to send it:

| | DoP, "DSD over PCM" | Native |
| --- | --- | --- |
| **How** | 16 DSD bits in each 24-bit sample, marked in the top byte with `05`, `FA` in turn | as raw data, ALSA format `DSD_U32_BE` or similar |
| **Needs** | a DAC that knows DoP, nothing in Linux | an entry for the DAC in the kernel's list ([`quirks.c`](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/sound/usb/quirks.c)) |
| **PCM rate for DSD64 / 128 / 256** | 176.4 / 352.8 / 705.6 kHz | 88.2 / 176.4 / 352.8 kHz in 32-bit words |
| **Danger** | a DAC that does not know it plays an ultrasonic tone at about -27 dBFS (the markers 0x05 and 0xFA, taken as PCM); any volume change on the way turns it into noise | sent as PCM by mistake: loud noise |

In MPD: `dop "yes"`. If your DAC reports a raw format that Linux does not enable, try it without rebuilding the kernel (use the IDs from `lsusb`),
in `/etc/modprobe.d/dac.conf`:

```
options snd-usb-audio quirk_flags=1234:abcd:dsd_raw
```

This form with names needs a recent kernel, such as the 6.18 of Raspberry Pi OS
([documentation](https://github.com/raspberrypi/linux/blob/rpi-6.18.y/Documentation/sound/alsa-configuration.rst)). DoP standard:
[dsd-guide.com](https://dsd-guide.com/dop-open-standard). ZeeFlow carries both ways, and
[its specification](../protocol/zeeflow-v1.md#dsd) says what each demands: above all that silence in DSD is a pattern, never zeros.

**Changing between PCM and DSD** is a real switch in the DAC: another USB setting, for some DACs also a [command of the maker and pauses](https://github.com/torvalds/linux/blob/v6.18/sound/usb/quirks.c)
(`snd_usb_select_mode_quirk`). Close the card and open it again, with DSD silence on the DSD side. If your DAC still clicks, tell your player to wait longer.

## What goes wrong

| Problem | Why | Do |
| --- | --- | --- |
| Clicks through a hub | shared bandwidth, poor hub, poor power | plug the DAC straight in. High-speed hubs do work: our CM4 board has one built in |
| Clicks when the network is busy (Pi 3) | Ethernet and DAC share one USB bus and one controller | pace the sender: at 25 MB/s our USB network chip dropped packets in every burst; at 8 MB/s a steady stream lost none |
| A click now and then at 176.4 kHz and up | the processor was late for one 125 µs slot (Pi 3 class only) | keep other work off the core that takes the USB interrupt; see the CM3 note in [the RAM image](raspberry-pi-ram-image.md#4-boot-words-and-two-cores) |
| The DAC vanishes and returns | power, cable, USB autosuspend | a shorter cable, a better supply, `usbcore.autosuspend=-1` on the kernel command line |
| Only up to 96 kHz | the DAC runs at full speed (UAC1), or is in a compatibility mode | read its manual; `lsusb -t` must say `480M` |
| First second of a track missing | the DAC mutes while it locks to a new rate | send silence first. Our receiver sends about 0.3 s with the timed release; with ALSA only DSD starts with silence |
| Click at a rate change | the stream must stop and restart | normal; an upsampling host can keep one rate per family |
| Hum or whine | ground loop or supply noise over the cable, not data errors | another supply, a USB isolator that supports high speed |

## Ask your LLM

> Read `target/usb-output.md`. Here are `/proc/asound/cards`, `/proc/asound/DAC/stream0` and, during playback, `hw_params` and `lsusb -t`. Is the
> path bit-perfect? Which rates and formats can this DAC take, and what should I set in MPD?

> Write a small C program for my target: read S32_LE stereo from standard input, play it on `hw:CARD=DAC,DEV=0` with a 500 ms buffer and
> 100 ms periods, no conversion, and count underruns. Refuse any format or rate the DAC does not offer. Silence first, for 300 ms.
