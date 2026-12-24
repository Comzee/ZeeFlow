# A target that is a UPnP renderer

**What it is:** a small Linux computer beside the DAC. Phone apps see it as a streamer; it fetches each track itself and plays it.
**You want it when** you need no DSP host. With a host, use a [ZeeFlow target](../../target/README.md) instead. New to the words? [README](README.md).

The recipe uses two free programs:

- **[MPD](https://www.musicpd.org/)** (Music Player Daemon, GPL-2.0-or-later) fetches, decodes and plays.
- **[upmpdcli](https://www.lesbonscomptes.com/upmpdcli/)** (LGPL-2.1-or-later) speaks UPnP to the app and tells MPD what to do. It never touches the sound.

| Stage | What | Status |
| --- | --- | --- |
| [1. Normal Linux](#stage-1-mpd-and-upmpdcli-on-a-normal-linux) | packages, ALSA, one evening | `written from documentation, not yet tried` on a DAC; see below |
| [2. Clean RAM system](#stage-2-the-clean-ram-system) | the same two programs, almost nothing else | `built and measured by us` |
| [3. Our own output](#stage-3-an-output-without-alsa) | MPD writes into a timed driver, not ALSA | `built and measured by us` |

## Stage 1: MPD and upmpdcli on a normal Linux

`Status: written from documentation, not yet tried` with a DAC. We ran these packages with nearly these settings on Debian 13 in a container,
with a silent output (MPD 0.24.5, upmpdcli 1.10.2): discovery, play, next track and reading the volume worked.

For Debian 13 or Raspberry Pi OS based on it. First find the DAC's name as in [raspberry-pi.md](../../target/raspberry-pi.md), steps 1 to 3.

**1. Install.** Debian has MPD. upmpdcli comes from its author's repository ([instructions](https://www.lesbonscomptes.com/upmpdcli/pages/downloads.html)):

```sh
sudo apt install -y mpd mpc curl ca-certificates
sudo curl -fsSL -o /usr/share/keyrings/lesbonscomptes.gpg https://www.lesbonscomptes.com/pages/lesbonscomptes.gpg
# PC, or Debian: upmpdcli-trixie.sources.  Raspberry Pi: upmpdcli-rtrixie.sources
sudo curl -fsSL -o /etc/apt/sources.list.d/upmpdcli.sources https://www.lesbonscomptes.com/upmpdcli/pages/upmpdcli-rtrixie.sources
sudo apt update && sudo apt install -y upmpdcli
```

**2. `/etc/mpd.conf`**, the whole file:

```
user             "mpd"
bind_to_address  "127.0.0.1"
zeroconf_enabled "no"
auto_update      "no"
restore_paused   "no"
replaygain       "off"
volume_normalization "no"
audio_buffer_size "32 MB"

resampler {
    plugin  "soxr"
    quality "very high"
}
audio_output {
    type        "alsa"
    name        "DAC"
    device      "hw:CARD=DAC,DEV=0"
    mixer_type  "none"
}
```

Keep the `user` line: Debian starts MPD as root, and only this line makes it give that up.
`hw:` gives the DAC to MPD directly: nothing in between converts. There is no `state_file` and no `music_directory`: the renderer keeps nothing.

**3. `/etc/upmpdcli.conf`:**

```
friendlyname = Living Room
avfriendlyname = Living Room
upnpiface = eth0
upnpav = 1
openhome = 0
ownqueue = 1
checkcontentformat = 0
```

- `openhome = 1` adds the [OpenHome](README.md#upnp-av-openhome-dlna) device. Then only one app at a time should use the box.
- `checkcontentformat = 0`: with `1`, upmpdcli refuses a track whose description is missing or names an unknown type. We saw it refuse an empty
  description with error 501; with `0` the same request was accepted.

**4. Start.** The socket unit would open MPD to the whole network and ignore `bind_to_address`, so turn it off:

```sh
sudo systemctl disable --now mpd.socket
sudo systemctl enable --now mpd upmpdcli
sudo systemctl restart mpd upmpdcli
```

## Volume: read this before the first play

| `mixer_type` | Effect | Choose it when |
| --- | --- | --- |
| `"none"` | always full level; the app's slider does nothing | the amplifier or DAC has the volume control. Bit-exact |
| `"hardware"` | the slider moves the DAC's own control, if ALSA shows one (`amixer -c DAC scontrols`) | your DAC has one. The samples stay untouched |
| `"software"` | MPD scales the samples. 100 % is untouched, below that no longer bit-exact | nothing else can turn it down |

> **`none` is full level at once. `software` starts at 100 % too, unless MPD kept an older value in a `state_file`.** The first track after
> power-on can be as loud as your system goes. Turn the amplifier down first, or let a start script send `mpc volume 20`.

A restart of MPD does the same. In one of our tests the command that lowered the volume then failed, and the next tracks played at full level. So a
script should *read the volume back* before it plays.

## Rates, resampling, DSD

- **By default MPD plays each file at its own rate** if the DAC takes it, and converts only if not. Look at what really reaches the DAC while it
  plays: `cat /proc/asound/card*/pcm*p/sub*/hw_params`.
- **Limit the rates** (for S/PDIF, or a DAC that you want to run at some rates only) inside `audio_output`:
  `allowed_formats "44100:*:2 48000:*:2 88200:*:2 96000:*:2 176400:*:2 192000:*:2"`. MPD takes the first match, else the best it finds there.
  Do not use `audio_output_format` or `format` with one fixed rate: 44.1 kHz music would then become 48 kHz or the reverse.
- **The resampler** is `soxr`. `quality "custom"` with `precision "28"` lets SoX compute in double precision. We compared: in double
  precision the 24-bit result of one filter was the same, sample by sample, as with exact integers; in single precision (`"20"`) a fifth of the
  samples differed, by up to 8 steps of the 24-bit scale. That is about -146 dB, the size of the rounding error of a 24-bit word.
- **DSD** (`.dsf`, `.dff`): *native* if the driver knows the DAC, automatic; *DoP*, DSD packed as PCM, with `dop "yes"`, only if the manual says the
  DAC takes it; else MPD converts to PCM. In the wrong mode DSD is loud noise: test it quietly.
- **Heavy upsampling does not belong here.** That is the [host's](../../host/README.md) job.

## Gapless

It needs three things: the app sends the next track early (`SetNextAVTransportURI`), upmpdcli puts it in MPD's queue, and MPD opens it before the
current one ends. The last two work without settings. In the app, look for "gapless" and switch it on.

- **Same rate:** one unbroken stream. We compared bytes: the join of two tracks had no sample missing or added.
- **Rate changes** (44.1 to 96 kHz): the output must stop and start again; many DACs mute for a moment. Normal.
- **The next track arrived too late:** upmpdcli accepts it, nothing plays. The app must notice "stopped" and press play.

## The whole track in RAM

If the target has the complete track early, nothing more happens on the network while it plays. What MPD offers:

| Setting | What it really does | Holds a whole track? |
| --- | --- | --- |
| `audio_buffer_size` | decoded sound ahead of the output; default 4 MB | **yes, up to just under 128 MB** |
| `input_cache` | keeps whole files, up to half its size each | **no: only files from a local path.** The source says so, up to 0.25.3: remote files are still to be done |
| curl input | 512 KB of compressed data, fixed | no |

`audio_buffer_size "127 MB"` is the largest value MPD accepts (32,767 blocks of 4 KB; checked in the source of 0.24.4 and 0.25.3). With `"128 MB"`
MPD 0.24.5 crashed at the start. It holds:

| Track | Fits completely |
| --- | --- |
| 44.1 kHz / 16 bit | 12.4 min |
| 44.1 kHz / 24 bit, or MP3 and AAC | 6.2 min |
| 96 kHz / 24 bit | 2.9 min |
| 192 kHz / 24 bit | 1.4 min |
| DSD64, played as DSD | 3.1 min |

We tried it, on a PC with a silent output and the server on the same computer: a one-minute 192 kHz / 24-bit file of 69 MB was fetched whole within
0.06 s; with the default 4 MB the download was still running after 4 s. Memory use of MPD: 159 MB against 84 MB.

- **The start:** MPD starts after 1 s of decoded sound, so a big buffer does not delay the start. It loads the *next* track as soon as the
  app names it and there is room, so that work falls into the current track.
- **Longer tracks** fit in part: much is loaded at the start, the rest is topped up.
- **More than that**, not tried by us: change the limit in MPD's source (`GetBufferChunks` in `src/config/PlayerConfig.cxx`) and build it yourself; or
  write an own small renderer that downloads to `/dev/shm` first and then plays the local file.
- Sums and trade-offs for longer or upsampled tracks: [ram-preload.md](../../docs/concepts/ram-preload.md).

## HTTPS and the clock

Tidal, Qobuz and most radio stations use HTTPS. The renderer checks the certificate against *today's date*. Many small boards have no battery
clock, so after power-on they are in the past, and every secure address fails.

- Normal Linux sets the time by itself once it has a network. Check: `timedatectl`. The certificate list is the package `ca-certificates`.
- In a small own system: get an address (DHCP), then set the time by NTP, repeat every 10 s until it worked, then a few times a day.
- **Do not switch the check off** (`verify_peer "no"`).
- If your network blocks time servers, use an app that relays the stream ("proxy").

## Cores

For stage 1, with plain ALSA, give MPD the isolated core, as in [the Pi recipe, grade 2](../../target/raspberry-pi.md#grade-2-the-same-system-tuned).

For stage 3 it is the other way round, because the driver needs that core. Put `CPUAffinity=0` under `[Service]` with `sudo systemctl edit mpd`, the same for `upmpdcli`, and keep the interrupts there too; core 1 stays free for the
output: [isolation-and-interrupts.md](../../docs/kernel/isolation-and-interrupts.md). Debian's MPD service already allows real-time priority 40; that prevents dropouts under load, nothing else.

## Stage 2: the clean RAM system

`Status: built and measured by us`, on a Raspberry Pi CM4 with an I2S output board. Limits of that statement are at the end of this page.

The code: [`target/upnp-image/`](../../target/upnp-image/README.md) builds the card on your PC. The system is the one of
[raspberry-pi-ram-image.md](../../target/raspberry-pi-ram-image.md): kernel plus one RAM file system, card not needed after boot. What UPnP adds to it:

| Part | What we did | Why |
| --- | --- | --- |
| MPD | built from source with only: curl, FLAC, a small FFmpeg (MP4, ALAC, AAC, WAV, AIFF), MP3, Vorbis, Opus, WavPack, DSD, soxr, one output | Debian's package pulled in 305 packages, 589 MB |
| upmpdcli | 1.10.2 with its libraries libnpupnp and libupnpp; no OpenHome, no media server, no plugins, so no Python | one job |
| Also needed | DHCP client, small NTP client, certificate list, SSH for service | see HTTPS above |
| Start order | network, clock, output driver, MPD, then upmpdcli **after the address is there** | it announces the address it finds at its start |
| New address, or a service stops | upmpdcli is restarted; a loop starts any service again after 3 s | apps would call the old address; a missing network must not restart the board |
| Kept on the card | SSH key, name, own copies of the two config files | all else is gone at power-off |
| Core 0 | network, MPD, upmpdcli, SSH, DHCP, clock | `maxcpus=2 irqaffinity=0 rcu_nocbs=1 isolcpus=domain,1` |
| Core 1 | the output driver's refill, nothing else | [timed-release.md](../../target/timed-release.md) |

If you give such an image away: MPD and others are GPL. You must then also offer their source, your changes included. Login is by your SSH key; the
build can also leave root without a password, which is acceptable only in a home network you trust.

## Stage 3: an output without ALSA

MPD outputs are plug-ins. Ours, [`mpd-zfrelease`](../../target/upnp-image/mpd-zfrelease/ZfreleaseOutputPlugin.cxx), puts samples into the memory of our
[timed driver](../../target/timed-release.md) in place of ALSA. What it does, and what one for another driver has to do:

| MPD calls | The plug-in does |
| --- | --- |
| `Open` | choose the rate: the file's own if offered, else the nearest of the same family; ask for 32-bit stereo; start the driver; write two periods of silence as a lead |
| `Play` | copy samples, then publish the new write position. Never write over samples not yet played |
| `Delay` | say how long until there is room. MPD waits there, so a stop command gets through |
| `Drain` | play out the rest, then stop |
| `Cancel`, `Close` | drop what is queued. **Keep the device open**, so clocks keep running and the DAC does not lose lock |

It holds 250 ms, plus the lead. It refuses to run on the output's core. If the driver's read position does not move for 2 s, it reports an error, and MPD
opens it again. It is compiled into MPD, so it is GPL-2.0-or-later, unlike the MIT parts of this repo. For a DAC that takes only 44.1 and 48 kHz it can
also bring 88.2 to 192 kHz down itself, in [exact integer arithmetic](../../target/upnp-image/decimator/SPEC.md).

[`test/play.sh`](../../target/upnp-image/README.md#test) runs all of this on a PC, without a Pi or a DAC: tracks at the renderer's own rate come out of a
simulated driver sample for sample as they are in the file, two in a row without a gap.

### Measured

CM4, two cores, highest rate set to 48 kHz, files from a server on the home network, 10 s each. All rows: 0 underruns; core 1 idle to 0.0 %, 23 to 30 interrupts a second.

| File | Sent to the DAC | Core 0 busy | Interrupts/s on core 0 |
| --- | --- | --- | --- |
| FLAC 44.1 kHz / 16 | as it is | 0.4 % | 205 |
| FLAC 48 kHz / 24 | as it is | 1.1 % | 232 |
| FLAC 96 kHz / 24 | 48 kHz, soxr | 2.5 % | 435 |
| FLAC 192 kHz / 24 | 48 kHz, soxr | 4.9 % | 856 |
| DSD256 | 44.1 kHz, soxr | 18.6 % | 1,538 |

An earlier run played 44.1 to 192 kHz at their own rates, also without underrun. From "play" to sound: 0.36 s from the home network, 0.54 and 0.75 s from
an internet stream. Against plain ALSA it has measurably fewer wake-ups, so a more even load beside the DAC.

**Not shown:** the finished card has started only in an emulator (QEMU); on the board, the same system ran from RAM on an already
running kernel. No play lasted hours. The control point was our own test program, not a phone app.

## Other renderers

| Program | Licence | Remarks |
| --- | --- | --- |
| [gmrender-resurrect](https://github.com/hzeller/gmrender-resurrect) | GPL-2.0 | one small program on GStreamer, no MPD. Handles the next track. Easy to start: `gmediarender -f "Name"` |
| [Rygel](https://gitlab.gnome.org/GNOME/rygel) | LGPL-2.1 | GNOME's server and renderer, for a desktop; also GStreamer |
| moOde, Volumio, others | see each | complete Raspberry Pi systems with a web page; UPnP is one switch in their menus |
| [foobar2000](https://www.foobar2000.org/releasenotes-2.25) | closed, free | since 2.25 a Windows PC can be a renderer: Preferences, Networking, UPnP remote control |

## Check that it works

1. The app, or the [search program](README.md#check-that-it-works), finds the name.
2. Volume low. Play. `mpc status` shows the address and the time running.
3. `hw_params` (above) shows the file's rate and at least its bits.
4. An album without pauses plays through. Then play two tracks of different rates.
5. A streaming track plays right after power-on: clock and certificates are good.

## What goes wrong

| You see | Look at |
| --- | --- |
| app does not find it | [control-points.md](control-points.md#device-not-found); is upmpdcli running, on the right `upnpiface`? |
| found, but "action failed" | `checkcontentformat = 0`; `journalctl -u upmpdcli` |
| track skipped at once | `journalctl -u mpd`: address not reachable, format unknown, HTTPS and clock |
| "Device or resource busy" | another program holds the DAC, for example PipeWire: use a system without a desktop |
| 24-bit WAV or AIFF is noise or fails | a known fault over HTTP; let the server send FLAC |
| MPD does not start after a change | `audio_buffer_size` too large, or a missing line break in `mpd.conf`: each setting on its own line |
| slider does nothing | `mixer_type "none"`, as chosen |

## Ask your LLM

- "Read `protocol/upnp/as-target.md` and `target/raspberry-pi.md`. My board is [...], my DAC is [paste `aplay -l`]. Write `mpd.conf` and `upmpdcli.conf`
  with a safe start volume, and a script that checks steps 1 to 5."
- "Read `protocol/upnp/as-target.md` and `target/timed-release.md`. Plan an MPD output plug-in for my driver. List each MPD call, what it may block on,
  and how you test it without a DAC."
- "My tracks are up to 20 minutes at 192 kHz. Read 'The whole track in RAM' and design a small renderer that downloads to `/dev/shm` first."
