# The UPnP renderer image

Turns a Raspberry Pi CM4 into a UPnP renderer: a phone app finds it, names a track, and the board fetches, decodes and plays it. The
system is the clean RAM image of [`../image/`](../image/README.md) with [MPD](https://www.musicpd.org/) and
[upmpdcli](https://www.lesbonscomptes.com/upmpdcli/) in the place of the ZeeFlow receiver. MPD plays through our own output into the
[timed-release module](../driver/README.md), with no ALSA. What UPnP is, the settings and what we measured:
[the guide page](../../protocol/upnp/as-target.md).

`Status: built and measured by us` for the system on a CM4 over I2S; the limits are under [Not verified](#not-verified).

> **It starts at full level after every power-on.** Turn the amplifier down before the first track, or the app's slider before "play".

## What is here

| Path | What |
| --- | --- |
| `build.sh`, `mkcard.py`, `inputs.lock` | the whole build, the card file and its check, the pinned downloads |
| `userland/` | MPD, upmpdcli and their libraries, cross-built for the CM4 in a Debian container; MPD with one output, ours |
| `mpd-zfrelease/` | MPD's output `type "zfrelease"`. The comment at its top says how a stream becomes frames in the module's ring |
| `decimator/` | 88.2, 96, 176.4 and 192 kHz to 44.1 or 48 kHz in exact integer arithmetic; [its specification](decimator/SPEC.md) |
| `sntp/zf-sntp.c` | sets the clock at start: a Pi has none, and HTTPS needs the date |
| `rootfs/` | start scripts, configuration, and `zf-upnp`, the command for the person who owns the box |
| `test/` | a small UPnP control point, a simulated module, the two tests below |

## Build

You need an x86 PC with Docker, and Debian's or Ubuntu's `dosfstools mtools zstd cpio python3 curl`.

1. Build a kernel ([`../kernel/`](../kernel/README.md)), the module for it ([`../driver/`](../driver/README.md)) and the live image for your
   board ([`../image/`](../image/README.md), with `--receiver` and `--module`; add `--quiet` with a prod kernel). This gives `BOARD-VERSION.slot.vfat`.
2. Then:

```sh
./build.sh --base BOARD-VERSION.slot.vfat --authorized-keys ~/.ssh/id_ed25519.pub
```

It takes the firmware, kernel, start words, `/init`, busybox, module and the board's tuning from that image, unchanged; nothing of the
receiver, the slots or your board's SSH key. Write `out/pi-upnp-VERSION.card.img` to a card with Raspberry Pi Imager ("Use custom").
Keep the card you had: it is the way back. `--jobs N` uses more cores; each compiler process may take 700 MB.

`--no-password` instead of a key lets anybody on the network log in as root until you run `zf-upnp passwd`. Only for a home network you trust.

## Test

```sh
decimator/test.sh                                    # seconds
test/play.sh                                         # a few minutes the first time
test/qemu_boot.sh CARD.img KERNEL_DIR RUN_DIR        # with a cm4-nohz-dev kernel build
```

- `play.sh` runs the image's own arm64 programs under QEMU in a container without a network. It finds the renderer, plays FLAC files to a
  simulated module and compares every sample that came out. It needs no Pi and no DAC.
- `qemu_boot.sh` starts the finished card's system in an emulated Pi 4 and checks what runs. It deletes `RUN_DIR` first: name a new folder.
- `test/upnpctl.py` drives any renderer from a PC: `python3 -I test/upnpctl.py discover`, then `--name ZeeFlow playwait URL`.

## Configure

Log in with SSH, then `zf-upnp`:

| Command | What |
| --- | --- |
| `status`, `log mpd` | what runs, the address, the module's state; the last log lines |
| `name Kitchen` | the name the app shows (default `ZeeFlow`) |
| `maxrate 192000` | the highest rate played; faster music is brought down within its family. `off`: every rate the module offers |
| `edit mpd`, `edit upmpdcli` | change a configuration file and keep it |
| `passwd`, `reset NAME` | set a password; go back to the image's own file |

Everything runs from RAM. Kept on the card, in `zf-upnp/`: the SSH host key, and what these commands store.

**Rates.** Default ceiling: 192 kHz, which nearly every DAC and S/PDIF take. At or below it a file goes out as it is. `maxrate 48000` is for
a DAC that takes only 44.1 and 48 kHz, or that you want to run at those rates: 88.2 to 192 kHz then goes through `decimator/`, 18 bits with dither
(`decimate_bits` in `mpd.conf`); 352.8 kHz and up, and DSD, through SoX at 24 bits. DSD always becomes PCM.

**Volume.** MPD scales the samples; 100 % leaves them untouched. `mixer_type "none"` in `mpd.conf` fixes full level.

## How it fits

```
app ──UPnP──> upmpdcli ──> MPD: fetch, decode ──> zfrelease output ──┐
              └──────────────────── core 0 ───────────────────────┘  │
                                                                     v
              DAC <── I2S or USB <── timed-release module <── ring in RAM
                                     └── core 1, alone ─┘
```

The output holds 250 ms in the ring, plus two silent periods as a lead. It writes with plain memory stores, waits on time only, and
refuses to run on the module's core. The rules between the two are the driver's [contract](../driver/CONTRACT.md).

Listening on the network: SSH (22), upmpdcli's HTTP port, and UPnP discovery (UDP 1900). MPD answers only on the board itself.

## Not verified

- Card images from this build run on an UpStars C19 (CM4, I2S). Since then names of parts and commands changed; a card with the new names has
  started in the emulator so far.
- The figures in the guide come from the I2S module. This image with a USB DAC was not tried.
- The control point was `upnpctl.py`, not a phone app.

## Licences

| Part | Licence |
| --- | --- |
| `mpd-zfrelease/`, `sntp/` | GPL-2.0-or-later: the output is compiled into MPD, which has that licence |
| everything else here | MIT |

The filters in `decimator/` (`decim.c`, `decim.h`, `coeffs.h`, `bench.c`, `SPEC.md`) are the work of a collaborator, used with permission. They are an
option: without that folder everything still builds, and SoX does their rates.

No program of others is in this folder; the build downloads them: MPD (GPL-2.0-or-later), upmpdcli and libupnpp (LGPL-2.1-or-later),
libnpupnp (BSD), FFmpeg (LGPL-2.1-or-later), soxr (LGPL-2.1-or-later), dropbear (MIT), and the libraries in `LIBS-*.txt`. **If you give a
card image to somebody, you must offer the source of the GPL and LGPL programs too**, with `mpd-zfrelease/` and `decimator/` as part of MPD.
Do not give away an image that holds your key, and tell the other person about the login.

## Ask your LLM

> Read `target/upnp-image/README.md` and `target/image/README.md`. My board is [...] and my DAC is connected by [USB / I2S]. Run
> `test/play.sh` first and explain its output. Then list the commands from an empty folder to a finished card, and stop before writing one.

> Read `target/upnp-image/mpd-zfrelease/ZfreleaseOutputPlugin.cxx` and `target/driver/CONTRACT.md`. I want the volume to start at 20 % after
> every power-on. Show me the two or three places where that could be done, choose the safest, and extend `test/play_test.py` to check it.
