# Apps, music servers, networks and safety

Which app can play to your UPnP [target](as-target.md) or [host](as-host-input.md), where the music can come from, why a device is sometimes not
found, and how to stay safe. `Status: written from documentation, not yet tried`: we drove our renderer with a small test program of our own, not with
these apps. Checked in December 2026; prices and versions change.

**What to look for in an app:** gapless with *other* renderers, OpenHome if you want music to go on without the phone, your streaming service, and
whether it finds devices reliably in your Wi-Fi. Try the free version with your own target first.

## Control points

| App | Runs on | Licence | Gapless to a renderer | Notes |
| --- | --- | --- | --- | --- |
| [BubbleUPnP](https://bubblesoftapps.com/bubbleupnp/) | Android | closed; free with limits, paid key | yes, **off at first**: Settings, UPnP Tweaks | UPnP AV and OpenHome; Qobuz, TIDAL, own files, network folders |
| [Symfonium](https://symfonium.app/) | Android | closed; one-time price | yes, where the device can | a player for own collections and servers such as Navidrome and Jellyfin; UPnP is one of its outputs |
| [JPLAY](https://jplay.app/) | iPhone, iPad, Macs with M chip | closed; yearly or lifetime, 14-day trial | has a switch per device | UPnP AV; Qobuz, TIDAL, UPnP servers |
| [mconnect Player](https://apps.apple.com/us/app/mconnect-player/id503760460) | iPhone, iPad, Android | closed; paid, free "Lite" | advertised; some users report trouble | TIDAL, Qobuz, cloud folders |
| [Linn app](https://apps.apple.com/us/app/linn/id1292218680) | iPhone, iPad, Android | closed, free | OpenHome | made for Linn's own devices. **Kazoo**, the older app many guides name for OpenHome, is reported to be no longer developed |
| [foobar2000](https://www.foobar2000.org/) | Windows; also macOS, phones | closed, free | not checked | since [2.25](https://www.foobar2000.org/releasenotes-2.25) UPnP is built in, the Windows version; since 2.25.10 it also finds OpenHome devices, and as a renderer it plays gapless. The add-ons `foo_out_upnp` (obsolete) and `foo_upnp` (2015, 32-bit) are not needed |
| [Audirvana](https://audirvana.com/) | Windows, macOS, Linux | closed; subscription (Studio) or purchase (Origin) | yes, depends on the renderer | can upsample and sends finished WAV or DFF; [help page](https://help.audirvana.com/en/support/solutions/articles/202000059923-how-to-troubleshoot-upnp-connection) |
| [upplay](https://www.lesbonscomptes.com/upplay/) | Linux, Windows, macOS | GPL | yes | plain, by the author of upmpdcli; UPnP AV and OpenHome. Also usable as a test tool |

Roon and Spotify do not play to UPnP renderers; for Roon see [comparison](../comparison.md).

**[BubbleUPnP Server](https://bubblesoftapps.com/bubbleupnpserver2/docs/changelog.html)** is something else: a helper program for a PC or NAS. It can present
a plain UPnP AV renderer as OpenHome, so the queue no longer lives in the phone. Try it if music stops when the phone sleeps and your renderer has no
OpenHome. With upmpdcli you do not need it: set `openhome = 1`.

## Media servers

| Server | Runs on | Licence | Notes |
| --- | --- | --- | --- |
| [MinimServer 2](https://minimserver.com/) | NAS, PC, Mac, Pi | closed; [free Starter Edition, paid full licence](https://minimserver.com/licensing.html) | known for its handling of tags, classical music too |
| [Asset UPnP](https://dbpoweramp.com/asset-upnp-dlna.htm) | Windows, macOS, Linux, Pi, QNAP, Synology | closed; paid, 30-day trial | can convert for old devices: leave that off |
| [Jellyfin](https://jellyfin.org/) | nearly all | GPL | UPnP only with the [DLNA plug-in](https://github.com/jellyfin/jellyfin-plugin-dlna) (GPL-3.0). Set it to hand out originals |
| [Gerbera](https://github.com/gerbera/gerbera) | Linux, containers | GPL-2.0 | general media server, flexible |
| ReadyMedia (MiniDLNA) | Linux, many NAS and routers | GPL-2.0 | very small; plain folders and tags |
| upmpdcli's [own server](https://www.lesbonscomptes.com/upmpdcli/pages/upmpdcli-manual.html) | Linux | LGPL-2.1 | plug-ins for local files, Qobuz, TIDAL, Subsonic, radio |

**Check that the server hands out the original:** play a 96 kHz / 24-bit FLAC. The renderer must report 96 kHz and FLAC. MP3, 44.1 or 48 kHz means the server converts:
switch "transcoding" off for this device.

## Does the choice of app change the sound?

The app gives an address and leaves. If two apps give the same address, the renderer gets the same bytes. What *can* differ: another quality level of the
streaming service, conversion in the app or server, volume below 100 %, volume levelling, and how much network traffic there is while music plays. The first four change
samples: look at what the renderer reports. For the last we know of no published measurement at a DAC's output; a target that
[loads the whole track first](as-target.md#the-whole-track-in-ram) removes the music's part of it.

## Device not found

An app finds devices by a *multicast* message: one packet meant for all, to `239.255.255.250`, UDP port 1900. The device answers the app directly. Multicast
normally stays in one network. So check in this order:

| Check | Why |
| --- | --- |
| phone and target in the same network, no guest Wi-Fi, no VPN on the phone | guest networks and VPNs keep devices apart |
| iPhone: Settings, Privacy & Security, Local Network: app allowed | without it iOS blocks local devices |
| "AP isolation", "client isolation" off in the access point | it forbids Wi-Fi devices to talk to others |
| restart the app or its search | the message may be lost; UDP does not repeat by itself |
| does a wired computer find it? ([search program](README.md#check-that-it-works)) | if yes: Wi-Fi is the problem, not the renderer |
| firewall on the target: UDP 1900 in, and upmpdcli's TCP port, from 49152 up | fix the port with `upnpport = 49152` |
| target in a container: network mode "host" | a container bridge does not pass multicast |
| found at first, gone after some minutes | often *IGMP snooping*, below |

**IGMP snooping** makes a switch send multicast only to ports that asked for it. It needs one device, the *querier*, usually the router, that asks again regularly. With
snooping on and no querier, the lists run out and discovery dies after minutes. Turn the querier on, or snooping off. A home network can do without it, unless your provider sends TV by multicast.

**Wi-Fi** sends multicast slowly and without confirmation; some access points filter it or turn it into single copies ("multicast enhancement", "IGMP proxy"). If
discovery is unreliable, toggle that option. Connect the target by cable in any case.

### Across VLANs

A VLAN is a separate network on the same cables. SSDP does not cross it, and an **mDNS repeater does not help**: mDNS is another protocol, with another address
and port. In order of preference:

1. **Put phone and target in the same network.** Simple, and it stays that way.
2. **A relay on the router** that copies port 1900 between the networks, for example [udpbroadcastrelay](https://github.com/marjohn56/udpbroadcastrelay) (GPL-2.0,
   also as a plug-in for OPNsense and pfSense): `--port 1900 --multicast 239.255.255.250`, with both interfaces; read about its `--msearch` option.
3. **A helper in both networks**, such as an own player with a web page: the phone needs only the web page.

A relay carries only the discovery. Your firewall must also allow:

| From | To | What |
| --- | --- | --- |
| target | phone | the answer to the search: UDP, from port 1900 or another one, to the port the phone used |
| phone | target | TCP to the description and control port |
| target | phone | TCP for events, to a port the phone names |
| target | server | TCP to the server's port, for the music |

Some renderers and apps refuse partners from another network on purpose, and the current standard demands it for event addresses. So it can fail with all rules right.

## Safety

**UPnP has no login and no encryption.** Whoever is in the network can play, stop and set the volume to 100 %. The author of upmpdcli says it plainly: the
protocols have no security provisions, and the program should not run on a machine reachable from the internet.

- **Never forward** port 1900 or a UPnP port on the router, and never put a renderer or media server on a public address. For use away from home: a VPN
  into your home network.
- **Not the same thing:** "UPnP" in a router's menu lets devices open ports to the internet by themselves (IGD). Audio does not need it. **Switch it off**; your
  renderers go on working.
- **Guests** get a guest Wi-Fi without access to the audio devices.
- **Limit loudness outside UPnP:** a fixed limit in the amplifier or in the host, because any app may send "100".
- **Keep the programs up to date.** The *CallStranger* fault of 2020 (CVE-2020-12695) let a device be used to call strange addresses;
  [description](https://www.tenable.com/blog/cve-2020-12695-callstranger-vulnerability-in-universal-plug-and-play-upnp-puts-billions-of).
- **Give the target little:** no other data on it, MPD bound to `127.0.0.1`, a password for SSH.
- **Addresses from streaming services** contain temporary keys. They appear in logs of MPD and upmpdcli: remove them before you post a log.

## Ask your LLM

- "Read `protocol/upnp/control-points.md`. My phone does not find the target. Network: [router, access points, VLANs]. Lead me through the checks one by one and wait for my
  answer each time."
- "Read the VLAN part. My router is [OPNsense, OpenWrt, ...], phone in [network A], target in [network B]. Write the relay settings and the smallest set of firewall rules."
- "I have [phone] and [music collection, streaming service]. Pick an app and a server from this page, check their current prices and state, and say what to test in the trial."
