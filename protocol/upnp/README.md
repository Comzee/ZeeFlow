# UPnP: the standard that player apps already speak

**What it is:** a set of open rules by which a phone app can find an audio device in your home and tell it "play the file at this address".
**You want it** when you like an existing app, or when you do not need DSP on a host. **You do not want it** for the last step from a DSP host to
the DAC: that is what [ZeeFlow](../README.md) is for.

| Page | Read it to |
| --- | --- |
| this page | understand the parts and decide where UPnP fits in your chain |
| [as-target.md](as-target.md) | build a small box that any UPnP app can play to |
| [as-host-input.md](as-host-input.md) | let any UPnP app drive your DSP host |
| [control-points.md](control-points.md) | pick apps and music servers; fix "device not found"; stay safe |

## The three roles

| Role | Job | Examples |
| --- | --- | --- |
| **Media server** | has the music, answers "what do you have?", hands out files over HTTP | MinimServer, Asset, a NAS |
| **Renderer** | fetches a file, decodes it, plays it | a streamer, our target with MPD and upmpdcli |
| **Control point** | the remote control: browses the server, commands the renderer | an app on a phone |

One device can have several roles. **The sound never passes through the control point**, unless the music is stored on the phone or the app
acts as a relay ("proxy").

```
              browse                        "play this address"
  SERVER  <------------  CONTROL POINT  ------------------------>  RENDERER ---> DAC
     ^                                                                |
     +------------------- HTTP GET: the renderer fetches the file ----+
```

For a streaming service the address points to the internet, and the renderer fetches from there. It then needs a correct clock and
certificates for HTTPS ([why](as-target.md#https-and-the-clock)).

## What happens on the network

| Step | How | Plain meaning |
| --- | --- | --- |
| **Discovery** (SSDP) | UDP multicast to `239.255.255.250`, port 1900 | the app calls "any renderers here?"; each answers with the address of its description. Devices also announce themselves |
| **Description** | XML over HTTP | name, unique id, the services it has and where to call them |
| **Control** (SOAP) | HTTP POST with XML | "set this address", "play", "volume 40" |
| **Eventing** (GENA) | the app subscribes; the device sends HTTP messages back | "now playing", "volume changed" |
| **The music** | normally HTTP GET, renderer to server | an ordinary download |

A renderer has three services: **AVTransport** (play, stop, seek, next track), **RenderingControl** (volume, mute) and **ConnectionManager**
(which formats it takes). The exact lists are in [as-host-input.md](as-host-input.md#the-smallest-renderer-that-works).

The standards are public: [UPnP Device Architecture](https://openconnectivity.org/upnp-specs/UPnP-arch-DeviceArchitecture-v2.0-20200417.pdf) and
[AVTransport:1](http://www.upnp.org/specs/av/UPnP-av-AVTransport-v1-Service.pdf). Version 1 of the services is enough for audio.

## Who fetches decides much

The renderer pulls the file at its own speed. Two things follow.

- **The network carries no timing.** The DAC's clock, or the renderer's, sets the pace. Network jitter matters only if a buffer runs empty.
- **A renderer may fetch the whole file at once and then be silent on the network.** The file is small: it has not been upsampled yet. In our
  test MPD fetched and decoded a one-minute 192 kHz / 24-bit file in 0.06 s and then fetched nothing more (same computer, no real network;
  [the setting and its limits](as-target.md#the-whole-track-in-ram)). A server that can go idle no longer has to be clean:
  [the premise](../../docs/concepts/premise.md).

The price: the renderer must decode, and do any conversion, beside the DAC. In our build that cost under 5 % of one core for PCM.

## UPnP AV, OpenHome, DLNA

| | Where is the queue? | What it means for you |
| --- | --- | --- |
| **UPnP AV** | in the **app** | the app sends one address, later the next one. If the phone sleeps or leaves, music stops after the tracks already sent |
| **OpenHome** | in the **renderer** | the app may leave; several apps see the same queue. An extension made by Linn, on top of UPnP |
| **DLNA** | as UPnP AV | an industry label: UPnP AV plus stricter rules on file formats and flags. "DLNA renderer" in an app means a UPnP AV renderer |

**Gapless** needs the next track before the current one ends. In UPnP AV that is the *optional* command `SetNextAVTransportURI`: app and renderer must
both support it. In OpenHome the renderer has the whole queue anyway. If you want both worlds, upmpdcli offers both on one box, but use one at a
time: two apps with two ideas of the queue disturb each other.

## UPnP and ZeeFlow compared

| | UPnP AV | [ZeeFlow](../zeeflow-v1.md) |
| --- | --- | --- |
| Carries | a file, usually compressed, at its own rate | finished samples, after the DSP |
| Direction | renderer fetches over HTTP | target asks, host answers: 100 ms at a time |
| Work on the box at the DAC | HTTP, HTTPS, unpacking, decoding, perhaps resampling | copy samples to the output |
| Control | play, stop, seek, volume, next | none: only start and end of a stream |
| Discovery | built in | none: you type an address |
| Apps | very many | the ones you write |
| Volume | a command to the renderer | never on the wire: the host does it before the last rounding |
| Login, encryption | none | none |

The two do different jobs and combine well: UPnP *into* the host, ZeeFlow *out of* it. Others are in the [comparison](../comparison.md).

## Three places for UPnP in PLAYER -> HOST -> TARGET

**1. App to target.** `app / server -> target (renderer) -> DAC`

No host, so two boxes at most. This is the one we built and measured. DSP is limited to what fits on the target: volume, a resampler.
Choose it for files that should play as they are, for a DAC that does its own upsampling, or as a first step. -> [as-target.md](as-target.md)

**2. App to host.** `app / server -> host (renderer) -> DSP -> ZeeFlow -> target -> DAC`

To the app, your host is just another streamer. The host fetches the track, upsamples it, and sends it on. You keep the app **and** the DSP. The host has the source file early and complete, so it can compute ahead. We have not built this. -> [as-host-input.md](as-host-input.md)

**3. Host as media server.** `host (server) -> any renderer -> DAC`

The host computes a finished track and offers it as a file. A bought streamer that will never know ZeeFlow can fetch it.
`Status: written from documentation, not yet tried`

- The streamer must accept the rate. Many stop at 192 or 384 kHz; its `GetProtocolInfo` lists file types, often not rates.
- FLAC or WAV. A normal WAV file ends at 4 GB: at 705.6 kHz / 32 bit that is 12.7 minutes.
- You need the length before you start, or an endless stream; with an endless stream seeking is lost.
- Turn off all volume, "loudness" and conversion in the streamer, or it changes your samples again.
- You cannot see inside: no underrun counters, no proof of what reaches the DAC.

## How to choose

| You want | Choose |
| --- | --- |
| phone app, files played as they are, no DSP | place 1 |
| phone app plus heavy upsampling | place 2 |
| own player with a web page, and DSP | [player](../../player/README.md) + [control API](../../player/control-api.md), without UPnP |
| a bought streamer as the last box | place 3, or place 1 with that streamer |
| music goes on when the phone leaves | OpenHome, or a player that keeps the queue itself |
| nothing on the network while music plays | place 1 with [the whole track in RAM](as-target.md#the-whole-track-in-ram) |

## Check that it works

From any computer in the same network, ask who is there. This needs only Python:

```python
import socket
m = ("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\n"
     "ST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n").encode()
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.settimeout(4)
s.sendto(m, ("239.255.255.250", 1900))
try:
    while True:
        d, a = s.recvfrom(4096); print(a[0], [l for l in d.decode().split("\r\n") if l.lower().startswith("location")])
except socket.timeout: pass
```

Each line is a renderer and the address of its description. Open that address in a browser: you see its name and services. No line: read
[device not found](control-points.md#device-not-found).

## What goes wrong

| You see | Usual cause |
| --- | --- |
| the app finds nothing | multicast blocked: Wi-Fi, VLAN, firewall |
| a pause between tracks | gapless off in the app, or no `SetNextAVTransportURI` in the renderer |
| music stops after one or two tracks | the phone slept: UPnP AV keeps the queue in the app |
| local files play, streaming service fails | wrong clock or missing certificates on the renderer |
| full volume at the first track | the renderer starts at 100 %: [volume](as-target.md#volume-read-this-before-the-first-play) |

## Ask your LLM

- "Read `protocol/upnp/README.md` and `docs/concepts/premise.md`. I have [these devices] and [this DAC]. Which of the three places for UPnP fits me,
  and what do I lose compared with ZeeFlow?"
- "Read `protocol/upnp/README.md`. Write a small Python program that finds the renderers in my network, and shows name, services and
  accepted formats of each. Standard library only, read only."
