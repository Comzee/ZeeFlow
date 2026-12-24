<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
  <img src="docs/assets/logo-light.svg" width="84" alt="">
</picture>

# ZeeFlow

**Build your own high-end audio player, on the computers you already have.**

Explanations, specifications and source code for the whole chain, from the music library to the DAC.
Open source, and free forever.

[What you get](#what-you-get) · [Start here](#start-here) · [Try it on one PC](docs/setups/try-on-one-pc.md) · [Build it with an LLM](docs/build-with-an-llm.md) · [Contribute](#contributions-are-welcome)

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/chain-dark.svg">
  <img src="docs/assets/chain-light.svg" width="860" alt="Player, then host, then target, then DAC">
</picture>

</div>

**The idea:** playback is three jobs with different needs, so each may run on the machine that suits it. The player can sit on any Windows PC, Mac or NAS. The host and the target are small, clean systems that do one thing.
Any two can share a box, and all three can. If the target loads the whole finished track into its memory first, the host need not be clean either.

**There are no binaries and no releases here.** Point an LLM coding assistant at this repo, tell it which computers you have, and build your own. It finds its instructions in [`AGENTS.md`](AGENTS.md).

![The player's web page, with eight invented albums](docs/assets/player.png)

## What you get

Start with one, and add the others whenever you like. Every link leads to how it is done.

<table>
<tr>
<td width="33%" valign="top">

<img src="docs/assets/icon-bits.svg" width="64" alt="">

### Bit for bit

The DAC gets the file's own samples. No system mixer, resampler or volume in the way, and a checksum to prove it.

**[Send them untouched →](docs/setups/all-in-one.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-ram.svg" width="64" alt="">

### The whole track in RAM

A five-minute CD track is 53 MB. Once it is loaded, the disk, the internet and the big computer can stall, and the music goes on.

**[Play from memory →](docs/concepts/ram-preload.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-ear.svg" width="64" alt="">

### Room and headphones

Correct what your headphones or your room add and take away, with your own curve or one that others have measured.

**[Correct it →](docs/correction.md)**

</td>
</tr>
<tr>
<td width="33%" valign="top">

<img src="docs/assets/icon-filters.svg" width="64" alt="">

### 100+ filters

Choose how your music is upsampled, from short and gentle to a million taps. In stereo at 768 kHz, a million taps take 3 to 6 % of one desktop core.

**[Pick your sound settings →](docs/sound-settings.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-noise.svg" width="64" alt="">

### Rounding noise, −53 dB

Noise shaping moves it up, out of the music: 53 dB less below 10 kHz than plain dither, at 705.6 kHz.

**[Dither and shape →](docs/dsp/dither.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-peaks.svg" width="64" alt="">

### No clipped peaks

54 % of [1,243 tracks we measured](docs/research/dsp/11-level-headroom-eq-convolution/intersample-peaks-measured.md) go over full scale between their samples. Headroom and a limiter catch them.

**[Leave room for peaks →](docs/dsp/level.md)**

</td>
</tr>
<tr>
<td width="33%" valign="top">

<img src="docs/assets/icon-pace.svg" width="64" alt="">

### The DAC sets the pace

ZeeFlow, our network protocol: the target asks for music, and gets one short burst every 100 ms.

**[Connect with ZeeFlow →](protocol/README.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-calm.svg" width="64" alt="">

### 20 interrupts, not 1,005

Per second, at the USB output: one transfer every 100 ms in place of one every millisecond, the length ALSA uses.

**[Timed release →](target/timed-release.md)**

</td>
<td width="33%" valign="top">

<img src="docs/assets/icon-watch.svg" width="64" alt="">

### Late by 13 µs at most

One processor core does nothing but play. Measured on a Raspberry Pi CM4 at 705.6 kHz, with timed release.

**[Keep a core for music →](docs/kernel/isolation-and-interrupts.md)**

</td>
</tr>
</table>

**More:** [break a ground loop](docs/setups/host-target-one-box.md#the-electrical-side) · [give the DAC a small computer of its own](target/README.md) · [run it from RAM, with its own kernel](target/raspberry-pi-ram-image.md) · [what matters, and what is measured](docs/concepts/what-matters.md)

## Start here

| You want to | Read |
| --- | --- |
| understand the idea | [the premise](docs/concepts/premise.md) |
| see it work first, on one PC, without a DAC | [try it on one PC](docs/setups/try-on-one-pc.md) |
| see which setup fits your computers | [the setups](docs/setups/README.md) |
| build it with an LLM | [build with an LLM](docs/build-with-an-llm.md) |
| see what each link changes, and what is measured | [what matters](docs/concepts/what-matters.md) |
| **switch a real DAC on for the first time** | [first power-on](docs/first-power-on.md): protect ears, headphones and speakers |
| choose filter, dither and format for your music and your DAC | [sound settings](docs/sound-settings.md) |
| find out why it does not play | [troubleshooting](docs/troubleshooting.md) |
| check what you built | [measure](docs/measure.md) |

## The parts

| Folder | What |
| --- | --- |
| [`player/`](player/README.md) | the player on Windows, macOS, Linux and in containers; its interface to the host; using other players |
| [`host/`](host/README.md) | the host: a clean VM, a dedicated PC, ARM boards, Windows, macOS; how much computer you need |
| [`target/`](target/README.md) | the target: Raspberry Pi, x86, other boards; USB and I2S output; the timed-release output |
| [`protocol/`](protocol/README.md) | ZeeFlow, the network protocol between host and target, with a small reference implementation; [UPnP](protocol/upnp/README.md) |
| [`docs/`](docs/README.md) | concepts, kernels, setups, measuring, and the research library |
| [`CREDITS.md`](CREDITS.md) | everything this repo uses from others, with its licence |

## How far each recipe has been tried

Every recipe carries one of these lines, and they mean what they say:

| Line | Meaning |
| --- | --- |
| `Status: built and measured by us` | it runs, and the figures on the page come from it |
| `Status: built by us, not measured` | it runs or its tests pass, but there are no figures |
| `Status: written from documentation, not yet tried` | put together from primary documentation; expect to fix a detail |

A page that is only a design says so.

What we built and use: a player in a container, a Linux VM as host, and Raspberry Pi compute modules as targets, over USB and I2S, with ZeeFlow; and one Pi target with UPnP.

**Both ends of the network link are here as code:** the [sender](host/sender/README.md) for the host and the [receiver](target/receiver/README.md) for the target, which plays
through ALSA on any Linux computer or through our kernel module. To hear music without a host, use [all in one](docs/setups/all-in-one.md) or a
[target with MPD](target/raspberry-pi.md).

## Contributions are welcome

Any and all of them, from anybody, whether you write code or not. For example:

- **Tell us what you built**: which computers, which DAC, what worked and what did not. Every recipe gets better when somebody has tried it.
- **Measure something.** Many good ideas here are waiting for their first measurement at a DAC's output.
- **Add a DAC or a board** to the kernel module, the images or the guide.
- **Bring a filter, a modulator, a better idea**, or a second version of something that is already here. Two good answers may both stay.
- **Correct us.** A wrong figure, an unclear sentence, a dead link: an issue with one line is enough.

Work made with an LLM is as welcome as any other. Say how you checked it, and name the source and licence of what comes from others.

## Free forever

ZeeFlow, the protocol and everything else in this repo, is open source and will always stay so, free of charge, for everybody. No paid edition, no account, no key.
Our code and texts are under the [MIT licence](LICENSE), the kernel module and patches, the MPD output and the small time client under the GPL, and what comes from others under its own licence, listed in [`CREDITS.md`](CREDITS.md).
