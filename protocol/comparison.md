# ZeeFlow and the other ways to move audio

Read this when you wonder whether something that exists already does the job. Often it does. The facts are public and were looked up in
December 2026; follow the links before you build on one. We have built ZeeFlow and [UPnP](upnp/README.md) ourselves; the rest is
`written from documentation, not yet tried`. The details, with sources, are in the [research on network audio protocols](../docs/research/protocols/README.md).

## Three questions that sort them all

1. **Who owns the clock?** The DAC (one room; nothing has to be corrected), the sender, or a shared network time (needed for several rooms).
2. **Pull or push?** Does the receiver fetch, or does the sender send at its own pace?
3. **What travels?** Files as they are, or finished samples? A host that upsamples to 768 kHz needs the second kind.

## The table

| System | Clock | Pull or push | Buffer | Control included | Open? | Runs on |
| --- | --- | --- | --- | --- | --- | --- |
| **ZeeFlow** | DAC | pull, 100 ms at a time | the target decides: 0.4 s to a whole track | none; stop only | open specification, this repo | anything with TCP; written for Linux |
| **UPnP AV** | DAC in practice; the standard leaves the transport open | pull of a file over HTTP | the renderer decides | play, stop, seek, volume, next track; discovery | [public standard](https://openconnectivity.org/developer/specifications/upnp-resources/upnp/) (ISO/IEC 29341); many programs | nearly everything |
| **OpenHome** | as UPnP; its Songcast sends in real time, timed by the sender | pull; Songcast: push | the renderer decides | adds a playlist kept on the device, and rooms with Songcast | open; [ohNet](https://github.com/openhome/ohNet) MIT, [ohSongcast](https://github.com/openhome/ohSongcast) BSD | mostly Linn, and software renderers |
| **AES67, RAVENNA** | shared network time (PTP) | push, RTP packets, 1 ms each as the common case | a few packets: milliseconds | none in AES67; RAVENNA adds discovery and set-up | published standard, the [AES](https://aes.org/publications/standards/preview.cfm?ID=96) sells the text; open code exists ([Linux daemon](https://github.com/bondagit/aes67-linux-daemon), GPL) | studio gear, Linux; needs switches that keep the packets on time |
| **AirPlay 1 and 2** | the sender; receivers correct to it | push with timestamps | about 2 s, AirPlay 2 from about 0.5 s | play, volume, discovery, rooms | not published; open receiver: [Shairport Sync](https://github.com/mikebrady/shairport-sync) | senders: Apple; receivers: many |
| **Roon RAAT** | the DAC, says [Roon](https://community.roonlabs.com/t/raat-and-clock-ownership/6915) | sent at the pace of the device's clock | on the device | complete, with volume and rooms | closed; an SDK for [partner makers](https://help.roonlabs.com/portal/en/kb/articles/roon-ready); needs Roon | Roon software and certified devices |
| **SlimProto** (Squeezebox, Lyrion) | the player's DAC when it plays alone; in a sync group the server corrects | pull of a stream over HTTP, started by the server | in the player, which reports how full it is | complete, one server for all | [described by its community](https://lyrion.org/reference/slimproto-protocol/); server GPL 2, player [squeezelite](https://github.com/ralph-irving/squeezelite) GPL 3 | server and players on Linux, Windows, macOS |
| **Snapcast** | the server's time; clients drop or repeat single samples | push over TCP, chunks with a time | 1 s by default, the same for all | volume, groups; no player of its own | [open](https://github.com/badaix/snapcast), GPL 3 | server Linux, macOS; clients also Windows, Android |
| **Network folder** (SMB, NFS) | DAC | pull: the player reads a file | the player's | none, it is a file system | open: [NFS, RFC 8881](https://www.rfc-editor.org/rfc/rfc8881), [SMB](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-smb2/5606ad47-5ee0-437a-817e-70c366052962) | every system |
| **Plain HTTP** | DAC | pull | the client decides | none; [ranges](https://www.rfc-editor.org/rfc/rfc9110#name-range-requests) allow seeking | open standard | everything |
| **USB over IP** | DAC, by USB's own feedback, through the network | USB transfers in both directions | very small: USB's own timing now crosses the network | whatever the USB device has | open: [protocol](https://docs.kernel.org/usb/usbip_protocol.html), in Linux itself (GPL) | Linux both ends; Windows: [client](https://github.com/vadimgrn/usbip-win2), [server](https://github.com/dorssel/usbipd-win) |

## In words

**UPnP AV and OpenHome.** Made for "play this file on that box": a control point hands over an address, the renderer fetches the file over
HTTP. That fits player to host, and a target that plays files as they are. Between host and target it fits less: the renderer expects a file with a
length and a type, may convert it, and decides itself when to fetch. It can carry processed audio as an endless or prepared WAV file, and
that works; see [as target](upnp/as-target.md). It has the one thing ZeeFlow lacks: thousands of apps and devices that already speak it.

**AES67 and RAVENNA.** For studios and stages: many channels, many devices, all in step, delay of a few milliseconds. Every packet is a
deadline, so the network, the switches and the receiver must all be on time, and the DAC's clock is steered to network time. The interoperable core
is 48 kHz ([44.1 and 96 kHz are optional](https://en.wikipedia.org/wiki/AES67)), far from 768 kHz. Its strengths, many channels in step at low delay, are for a hall; one DAC in a living room needs neither.

**AirPlay.** The sender's clock leads, so a receiver on another clock must stretch or shorten the audio a little: Shairport Sync does it by interpolation. Apple devices send it without extra software. Up to 24 bit / 48 kHz stereo in Shairport Sync, and no place for a host's 768 kHz stream.

**Roon RAAT.** By [Roon's description](https://community.roonlabs.com/t/raat-and-clock-ownership/6915) the same principle as ZeeFlow, "the clock near the DAC requests data", plus everything
around it: discovery, volume, rooms, metadata. If you own Roon and a Roon Ready device you have no need for ZeeFlow. You cannot build on it freely.

**SlimProto.** The oldest open system here and still alive. The server tells the player which HTTP address to fetch, and learns of buffer levels
and position from its reports. It is a finished system, and its player runs on small boards. Squeezelite can also upsample.

**Snapcast.** Open, and made for several rooms in step, typically within 0.2 ms by its own figures. The price is a sample dropped or
repeated now and then, so it is not bit-exact by design.

**SMB, NFS and plain HTTP.** All pull, all exact, with your player's own buffer. For whole files they are enough, also for a target that
**preloads** a finished track: there ZeeFlow adds little over an HTTP download of a WAV file. ZeeFlow adds something when audio is being computed while it plays: the format is stated first, the target controls every portion, a second sender is refused, and a crash is told apart from an end.

**USB over IP.** The host sees the DAC as if plugged in, so any player works, with all its bit depths and DSD. But USB audio is a transfer every
fraction of a millisecond, now with a network round trip in it. There is no deep buffer to cover a delay, so a late round trip can become a gap.

## What it comes to

- **One room, host with DSP, own target:** ZeeFlow, or HTTP if you preload.
- **One room, no DSP:** UPnP, or Lyrion with squeezelite.
- **Several rooms in step:** Snapcast, Lyrion, AirPlay 2, Roon.
- **Many channels at low delay:** AES67.

With exact samples and the DAC's own clock, all of these deliver the same data to the DAC. They differ in how much work the target has during play. The ones that
correct to a foreign clock change samples; how much depends on the method, and can be measured.

## Ask your LLM

- "Read `protocol/comparison.md`. I have (devices) and want (rooms, rates, apps). Which system fits, what do I lose, and what do I have to build?"
