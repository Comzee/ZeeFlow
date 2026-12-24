# Using somebody else's player

You do not have to write a player. If you like the app you have, find out **what it can hand over**. That decides where it plugs in:

| It can hand over | What that means | Where it plugs in |
| --- | --- | --- |
| **1. An address** (URL) of the original file | the host fetches the whole file, unchanged, faster than real time, and does its own timing | first choice, since nothing is re-timed or converted: into the host, by UPnP or a small adapter |
| **2. A stream**, sent as it plays | the sender sets the pace or re-encodes; no preloading of the whole track | into the host, with a buffer; expect gaps and drift to be your problem |
| **3. Only a sound card** | the program insists on playing to a device on its own computer | a virtual sound card: last resort, see below |

Status of this page: **written from documentation, not yet tried.**

## Which player can do what

| Player | Hands over | Recommended way in |
| --- | --- | --- |
| UPnP control points (BubbleUPnP, mconnect and others) | 1, an address on a media server | give the host a [UPnP input](../protocol/upnp/as-host-input.md), or [play straight to a target](../protocol/upnp/as-target.md) without a host. See [control points](../protocol/upnp/control-points.md) |
| foobar2000 (Windows) | 1 | [since version 2.25](https://www.foobar2000.org/releasenotes-2.25) it plays to UPnP devices without an add-on |
| Audirvana (Windows, macOS, Linux) | 1 | its UPnP output; [their help page](https://help.audirvana.com/en/support/solutions/articles/202000059923-how-to-troubleshoot-upnp-connection) |
| Music Assistant | 1, or one continuous stream | its [DLNA support](https://www.music-assistant.io/player-support/dlna/), up to 24 bit/192 kHz. See the note below |
| Lyrion Music Server (once Logitech Media Server) | 1 | an adapter, or a UPnP bridge plugin |
| Navidrome and other Subsonic servers | 1 | an adapter |
| Jellyfin | 1 | an adapter, or its [DLNA plugin](https://github.com/jellyfin/jellyfin-plugin-dlna) |
| Plex | 1 from the server; 3 from the Plexamp app | an adapter to the server |
| MPD and its clients | 2 or 3 | see below |
| Roon | 3 (its own network protocol is closed) | a virtual sound card |
| Browser, or a streaming service's own app | 3 | a virtual sound card, or a service you can reach through one of the players above |

"Adapter" means a small program: it reads the server's list, and tells the host "play this address" through the [control API](control-api.md). An LLM can write it; it needs no library, queue or web page of its own.

**Check the bits.** Every player above can change the sound before it hands it over: volume, loudness matching, crossfade, resampling, conversion to MP3. Switch all of it
off and let the host do it once. Music Assistant, for one, has [loudness matching on by default](https://www.music-assistant.io/faq/tech-info/) and decodes and re-encodes what it sends. To test: play a
file you know, and compare the samples that arrive at the host with the original.

## The servers, for an adapter

- **Navidrome / Subsonic.** `GET /rest/stream?id=<track>&format=raw` plus the login parameters. [`format=raw`](https://opensubsonic.netlify.app/docs/endpoints/stream/) turns conversion off. Search,
  albums and artwork are in the [same API](https://www.navidrome.org/docs/developers/subsonic-api/). It also has a [jukebox mode](https://www.navidrome.org/docs/usage/features/jukebox/), but that plays through a sound card of the server: type 3.
- **Jellyfin.** `GET /Audio/{itemId}/stream?static=true` sends the original file; everything is described in its [OpenAPI file](https://api.jellyfin.org/).
- **Lyrion.** Tracks are at `http://<server>:9000/music/<track id>/download`; lists and control go through [JSON-RPC](https://lyrion.org/reference/cli/using-the-cli/). An adapter that wants to
  appear as a player in the Lyrion app has to speak its [SlimProto](https://lyrion.org/reference/slimproto-protocol/) protocol. *Squeezelite* is a ready-made player that does; it plays to a sound card, or
  with `-o -` writes raw samples to a pipe (type 2).
- **Plex.** The server gives each track a file path under `/library/parts/...`, reached with a token; see its [developer documentation](https://developer.plex.tv/pms/). Plexamp also runs without a screen on a Raspberry Pi; there it plays to that
  Pi's own sound card, so it takes the place of our whole chain rather than feeding it.

Two traps. These addresses often **contain the login**, so do not write them to a log, and make one user for the host with read rights only. And the host must be able to **reach the server itself**, under a name or address that is valid outside the server's container.

## MPD

MPD is a player without a face: the phone app is only a remote control, and MPD opens the file and plays it. Two ways:

- **MPD instead of our player and host.** MPD plays to a DAC on its own machine. That is a complete chain, without our DSP.
- **MPD in front of our host.** Its [`httpd` output](https://mpd.readthedocs.io/en/stable/plugins.html) is an internet-radio style stream: endless, in one encoder format, at the speed of the music. Type 2. A virtual sound card on Linux does the same job.

A third way keeps the address: teach *your* player to answer MPD's [text protocol](https://mpd.readthedocs.io/en/stable/protocol.html). Commands like `addid <address>`, `play`, `seekcur`, `status` and `idle` are easy to serve, and every MPD app then controls
your chain while the host still gets addresses.

## Roon

Roon sends audio to [Roon Ready devices, computers running Roon or Roon Bridge](https://help.roonlabs.com/portal/en/kb/articles/raat) with its own protocol, RAAT, whose development kit goes to hardware makers. A hobby project cannot be a RAAT endpoint. The public
[extension API](https://github.com/RoonLabs/node-roon-api) controls playback, browses and shows artwork; it does not hand over audio. What remains is Roon Bridge on a computer with a virtual sound card. Roon has DSP of its own: if you own it, compare what it offers with what our host adds.

## Streaming services

Having paid for a subscription does not mean you may write a player for it. We looked at the public terms in December 2026; they change, so read them yourself. This is not legal advice.

| Service | What it offers to developers | Can our host get the track? |
| --- | --- | --- |
| TIDAL | an API for catalogue and playlists, open player kits | not under the [developer terms](https://developer.tidal.com/documentation/guidelines/guidelines-developer-terms): full tracks only in TIDAL's own player, no storing of content |
| Spotify | a [Web API and a browser player](https://developer.spotify.com/documentation/web-playback-sdk) for Premium users | no: sound stays in its player. The [policy](https://developer.spotify.com/policy) also forbids combining it with other services' streams |
| Qobuz | an API with a key you must be given; the key [may not be shared](https://static.qobuz.com/apps/api/QobuzAPI-TermsofUse.pdf) | only with a key of your own, inside its terms |
| Apple Music | [MusicKit](https://developer.apple.com/documentation/musickit) for apps | plays through Apple's player objects |
| Internet radio | plain addresses | yes: type 2 |
| Music you bought as files | your files | yes: nothing can be withdrawn |

- **Community libraries** exist for most services. They imitate the official apps, so they can break on any day, can be against the terms, and can put your account at risk.
- **The safer way** is a player with an agreement: foobar2000, Audirvana, Music Assistant, Roon and Lyrion add-ons differ in which services they carry and how officially. If such a player has a UPnP output, its music
  reaches your host as an address. Whether the service agrees is between you and its terms.
- **Never put a key, client secret, token or cookie in a public repository**, also not one taken from an app or from someone else's code.

## Last resort: a virtual sound card

A virtual sound card is a driver that looks like a DAC to the player and passes the samples to another program, which sends them to the host.

| System | Tool | Notes |
| --- | --- | --- |
| Linux | ALSA loopback, `sudo modprobe snd-aloop` | the player plays to `hw:Loopback,1,0`, you capture from `hw:Loopback,0,0`. The first program to open it fixes rate and format for both |
| Linux desktop | PipeWire null sink: `pactl load-module module-null-sink sink_name=zeeflow rate=44100 channels=2` | capture from `zeeflow.monitor`. PipeWire converts everything to its own rate unless [`default.clock.allowed-rates`](https://docs.pipewire.org/page_man_pipewire_conf_5.html) lists more |
| macOS | [BlackHole](https://github.com/ExistentialAudio/BlackHole) (GPL-3.0): `brew install blackhole-2ch` | up to 768 kHz, 32-bit float. Set the rate in *Audio MIDI Setup* |
| Windows | [VB-CABLE](https://vb-audio.com/Cable/) (donationware) | its "Hi-Fi Cable" is stated to be bit-perfect up to 24 bit/384 kHz if both ends have the same rate |

What you lose:

- **The rate does not follow the music.** The system often resamples everything to one rate. Look for "exclusive" or "bit-perfect" in the player and set volume to 100 %.
- **No preloading, no track borders.** The host sees an endless river of samples. It cannot load ahead, show a title or start a new rate cleanly.
- **More delay**, which matters for video.

### The clock problem

A file has no speed. A sound card does. The virtual card takes samples at the rate of *its* clock, a timer in the computer. The DAC plays at the rate of *its* crystal. Both say 44,100 per second, and neither is exact.

Suppose they differ by 50 parts per million, an ordinary amount. After an hour one side is 0.18 seconds ahead. If the DAC is faster, the buffer runs empty and you hear a gap; if it is slower, the buffer
overflows and samples are lost. A bigger buffer only delays it: half a second lasts under three hours.

| Cure | How | Price |
| --- | --- | --- |
| Steer the virtual clock | watch the buffer and nudge the card's speed: `PCM Rate Shift 100000` on the ALSA loopback; BlackHole since 0.5 | samples stay unchanged; you need the control loop |
| Resample continuously | an asynchronous resampler follows the buffer | works anywhere; every sample is recalculated |
| Start afresh in silence | empty and refill the buffer between tracks | simple; does not work for a track longer than the buffer lasts, or for gapless music |

[CamillaDSP](https://github.com/HEnquist/camilladsp) (`enable_rate_adjust`) does the first where it can and the second otherwise, on Linux, macOS and Windows. Study it before you write your own. With an **address** instead of a sound card the problem does not arise: the DAC's clock is the only one, and
the host simply keeps the buffer full. More in [clocks and buffers](../docs/concepts/clocks-and-buffers.md).

## Check that it worked

1. Play a 44.1 kHz and then a 96 kHz file. The host must report 44,100 and 96,000 as source rates. If both say 48,000, something resamples.
2. Play a file you made yourself and compare the received samples with it, bit by bit, after lining up the start.
3. For a virtual card: play for three hours and watch the buffer level. A steady climb or fall is clock drift.

## What goes wrong

| You see | Cause |
| --- | --- |
| The player finds no UPnP device | multicast does not cross a guest Wi-Fi, a VLAN or a container bridge |
| Plays, then stops after one track | the player starts each track itself and waits for a clean "stopped" from the host |
| A gap between tracks | the player does not send the next address early (`SetNextAVTransportURI`) |
| A click every few minutes from a virtual card | clock drift, or two programs fighting over the rate |

## Ask your LLM

- "I use <player>. With the first table of `player/other-players.md`, tell me which of the three types it is, and check it against the player's own documentation."
- "Write an adapter: read albums from my Navidrome server and hand them to a host through `player/control-api.md`. Use `format=raw`, and keep the login out of all logs."
- "Explain the clock problem in `player/other-players.md` with numbers for a buffer of 200 ms and a difference of 20 ppm."
