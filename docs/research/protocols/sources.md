# Sources for network audio protocols

All read 2026-12-23, by plain download; no copies are included here. "Read" levels: **full**, **part** (which part), **grep** (searched for named facts only). Code was read on the main branch of that day unless a version is given. Letters as in the
[library's README](../README.md#how-claims-are-graded); "secondary" means an encyclopedia in place of a text that is sold. What we could not read is in [open-questions.md](open-questions.md#what-could-not-be-read).

## Sender or server sets the clock

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| snapcast-readme | Snapcast, README | https://raw.githubusercontent.com/badaix/snapcast/develop/README.md | full | (c) how it works, typical deviation, GPL-3 |
| snapcast-binary | Snapcast, binary protocol | https://raw.githubusercontent.com/badaix/snapcast/develop/doc/binary_protocol.md | full | (a) message types, time exchange, optional login |
| snapcast-stream | Snapcast client, `stream.cpp` | https://raw.githubusercontent.com/badaix/snapcast/develop/client/stream.cpp | part: correction | (a) thresholds and limits of the correction |
| snapserver-conf | Snapcast, default server configuration | https://raw.githubusercontent.com/badaix/snapcast/develop/server/etc/snapserver.conf | part | (a) buffer 1,000 ms, chunk 20 ms, service names, default format |
| sendspin | Sendspin protocol specification, main branch | https://raw.githubusercontent.com/Sendspin/spec/main/README.md | most: overview, transport, clock, player; security in part | (a) buffer accounting, clear, clock filter, accuracy, formats, volume curve; licence and scope in the same repository |
| sendspin-site | Sendspin, project site | https://www.sendspin-audio.com/ | part | (c) status "Release Candidate 2" |
| shairport-readme | Shairport Sync, README | https://raw.githubusercontent.com/mikebrady/shairport-sync/master/README.md | full | (c) latencies, correction, the warning about an unpublished protocol |
| shairport-airplay2 | Shairport Sync, AirPlay 2 notes | https://raw.githubusercontent.com/mikebrady/shairport-sync/master/AIRPLAY2.md | full | (c) realtime and buffered streams, formats, PTP helper |
| shairport-conf | Shairport Sync, commented configuration | https://raw.githubusercontent.com/mikebrady/shairport-sync/master/scripts/shairport-sync.conf | part | (a) drift tolerance, resync threshold, interpolation |
| raop | C. Vasseur, "Unofficial AirPlay Protocol Specification" | https://nto.github.io/AirPlay.html | part: audio, discovery | (d) analysis of AirPlay 1: packets, resend, discovery |
| airplay-spec | OpenAirplay, AirPlay 2 specification, service discovery | https://openairplay.github.io/airplay-spec/service_discovery.html | part | (d) service names |
| ap2-rtsp | E. Cozzi, "AirPlay 2 Internals", RTSP | https://web.archive.org/web/2024/https://emanuelecozzi.net/docs/airplay2/rtsp/ | part, archived copy | (d) stream types, pairing |
| roc-features | Roc Toolkit 0.4, features | https://roc-streaming.org/toolkit/docs/about_project/features.html | full | (c) error correction, protocols |
| roc-resampler | Roc Toolkit 0.4, frequency estimator | https://roc-streaming.org/toolkit/docs/internals/fe_resampler.html | full | (b) controller and its measured behaviour |
| roc-licence | Roc Toolkit 0.4, licensing | https://roc-streaming.org/toolkit/docs/about_project/licensing.html | full | (a) MPL-2.0, OpenFEC's licences |
| vban | VB-Audio, *VBAN Protocol*, revision 13, September 2025 | https://vb-audio.com/Voicemeeter/VBANProtocol_Specifications.pdf | most | (a) header, rates, terms of use, advice on buffers |
| ohm | OpenHome wiki, Songcast OHM | http://wiki.openhome.org/wiki/Av:Developer:Songcast:Ohm | full | (a) audio message, halt and resent flags, sample numbers |
| netjack1 | JACK FAQ, NetJACK | https://jackaudio.org/faq/netjack.html | full | (c) variants, no loss tolerance |
| netjack2 | JACK wiki, NetJack2 walk-through | https://github.com/jackaudio/jackaudio.github.com/wiki/WalkThrough_User_NetJack2 | full | (c) master and slaves, discovery, audio adapter |
| pw-rtp | PipeWire, RTP source and sink modules | https://docs.pipewire.org/page_module_rtp_source.html | full | (a) latency, constant and direct time stamp modes |

## The DAC sets the clock

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| raat-clock | Roon forum, "RAAT and clock ownership", posts by Roon's staff, from 2015 on | https://community.roonlabs.com/t/raat-and-clock-ownership/6915 | full | (c) clock model against pull requests, the older protocol |
| raat-aoip | Roon forum, "RAAT vs AoIP protocols", post by Roon's staff, 2017-11-15 | https://community.roonlabs.com/t/raat-vs-aoip-protocols/33573 | staff posts | (c) 10 s buffer, start, pause, updates without firmware |
| raat-tcp | Roon 1.3 build 234 release notes, quoted in "DSCP/QoS tags for RAAT" | https://community.roonlabs.com/t/dscp-qos-tags-for-raat/106429 | full; the notes at second hand | (c) why UDP was replaced by TCP |
| raat-lost | Roon forum, thread on lost samples at an endpoint | https://community.roonlabs.com/t/huge-number-of-lost-pcm-samples-in-network-endpoint-output-alsa-software-device/13182 | staff posts | (c) dropouts are reported to the core; behaviour when there are many |
| raat-kb | Roon knowledge base, RAAT | https://web.archive.org/web/2023/https://help.roonlabs.com/portal/en/kb/articles/raat | full, archived copy | (c) principles, 1 ms aim, scripts, no patented technology |
| roon-ready | Roon knowledge base, Roon Ready | https://web.archive.org/web/2022/https://help.roonlabs.com/portal/en/kb/articles/roon-ready | full, archived copy | (c) formats, conversions, certification |
| upnp-critique | Roon forum, "What's wrong with UPnP", staff posts | https://community.roonlabs.com/t/whats-wrong-with-upnp/2101 | staff posts | (c) criticism of UPnP by a competitor |
| naa-clock | Roon forum, "HQPlayer NAA: who owns the clock", posts by HQPlayer's author, 2016 | https://community.roonlabs.com/t/hqplayer-naa-who-owns-the-clock/7874 | author's posts | (c) the DAC as clock, S/PDIF as the exception |
| naa-dsd | Roon forum, HQPlayer NAA thread, page 27, author's posts | https://community.roonlabs.com/t/hqplayer-naa-thread/176288?page=27 | author's posts | (c) DSD1024 with some DACs |
| naa-cable | The same thread, page 8 | https://community.roonlabs.com/t/hqplayer-naa-thread/176288?page=8 | author's posts | (c) when an endpoint is of use |
| naa-third | The same thread, page 38 | https://community.roonlabs.com/t/hqplayer-naa-thread/176288?page=38 | author's posts | (c) versions, third parties |
| naa-discovery | Roon forum, "HQPlayer no devices found", page 6, author's posts | https://community.roonlabs.com/t/hqplayer-no-devices-found-network-audio-adapter/239199?page=6 | author's posts | (c) discovery and its usual failures |
| slimproto | Lyrion, SlimProto protocol | https://lyrion.org/reference/slimproto-protocol/ | full | (a) messages and events; itself warns that the code is ahead of it |
| squeezelite-slimproto | Squeezelite, `slimproto.c` | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/slimproto.c | part | (a) discovery, capabilities, underrun report |
| squeezelite-h | Squeezelite, `squeezelite.h` | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/squeezelite.h | part | (a) default buffers, rates tested |
| squeezelite-man | Squeezelite, manual page | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/doc/squeezelite.1 | part | (a) DSD options |
| squeezelite-dsd | Squeezelite, `dsd.c` | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/dsd.c | part | (a) layouts, silence |
| squeezelite-dop | Squeezelite, `dop.c` | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/dop.c | full | (a) marker detection and renewal |
| squeezelite-output | Squeezelite, `output.c` | https://raw.githubusercontent.com/ralph-irving/squeezelite/master/output.c | part | (a) delay at a change between PCM and DSD, gain |
| lms-controller | Lyrion Music Server 9.1, `StreamingController.pm` | https://raw.githubusercontent.com/LMS-Community/slimserver/public/9.1/Slim/Player/StreamingController.pm | part: sync | (a) checks, start time |
| lms-sb2 | Lyrion Music Server 9.1, `Squeezebox2.pm` | https://raw.githubusercontent.com/LMS-Community/slimserver/public/9.1/Slim/Player/Squeezebox2.pm | part | (a) sync limits of a player |
| upnp-avt | UPnP Forum, AVTransport:3 | http://upnp.org/specs/av/UPnP-av-AVTransport-v3-Service.pdf | part: SetNextAVTransportURI | (a) next track, optional support |
| oh-playlist | OpenHome wiki, Playlist service | http://wiki.openhome.org/wiki/Av:Developer:PlaylistService | full | (a) identifiers, SeekId |
| pa-attr | PulseAudio, `pa_buffer_attr` | https://freedesktop.org/software/pulseaudio/doxygen/structpa__buffer__attr.html | full | (a) target length, smallest request, prebuffer |
| pa-streams | PulseAudio, audio streams | https://freedesktop.org/software/pulseaudio/doxygen/streams.html | full | (a) indexes, seeking, flush |
| pa-latency | PulseAudio, latency control | https://www.freedesktop.org/wiki/Software/PulseAudio/Documentation/Developer/Clients/LatencyControl/ | full | (c) advice: the highest latency that serves |
| pw-tunnel | PipeWire, Pulse tunnel module | https://docs.pipewire.org/page_module_pulse_tunnel.html | full | (a) 200 ms default |
| mpd-user | MPD, user's manual | https://mpd.readthedocs.io/en/stable/user.html | part: formats, DSD | (a) formats, DSD rates in bytes |
| mpd-plugins | MPD, plugin reference | https://mpd.readthedocs.io/en/stable/plugins.html | part: ALSA output, DSD decoders | (a) DoP warning, silence before a stop |
| mpd-silence | MPD, `Traits.hxx` | https://raw.githubusercontent.com/MusicPlayerDaemon/MPD/master/src/pcm/Traits.hxx | part | (a) 0x69 as DSD silence |
| usbip | Linux kernel, USB/IP protocol | https://docs.kernel.org/usb/usbip_protocol.html | full | (a) requests over TCP |
| virtualhere | VirtualHere forum, "USB Audio Cards via VirtualHere" | https://virtualhere.com/node/2988 | full | (c)(d) the seller's advice, a user's trouble |

## A shared network time

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| aes67-wiki | Wikipedia, AES67 | https://en.wikipedia.org/wiki/AES67 | full | secondary for the standard |
| ravenna-nut | RAVENNA, *AES67 and RAVENNA in a Nutshell*, 2020 | https://ravenna-network.com/wp-content/uploads/2020/02/AES67-and-RAVENNA-in-a-nutshell.pdf | full | (c) principles, discovery, licence claim |
| ravenna-cmp | RAVENNA, AES67 and ST 2110 comparison, version 3, 2024 | https://www.ravenna-network.com/wp-content/uploads/2024/04/RAVENNA_RAVENNA-AES67-ST-2110-Comparison_V03.pdf | full | (c) table of formats and features |
| ravenna-lkm | Merging RAVENNA/AES67 ALSA kernel module, README (mirror) | https://raw.githubusercontent.com/oyvv/ravenna-alsa-lkm/master/README.md | full | (c) formats, DSD, licences of the two parts |
| dante-admin | Audinate, *Dante Information for Network Administrators*, 2022 | https://community.extremenetworks.com/zxxfm75553/attachments/zxxfm75553/ExtremeSwitching_VSP_Fabric_Engine/2790/2/Dante-information-for-network-admins.pdf | full | (c) discovery, flows, Wi-Fi, EEE |
| dante-latency | Audinate, Dante Controller guide, latency | https://dev.audinate.com/GA/dante-controller/userguide/webhelp/content/latency.htm | full | (c) latency settings and negotiation |
| dante-clock | Audinate, Dante Controller guide, clock synchronization | https://dev.audinate.com/GA/dante-controller/userguide/webhelp/content/clock_synchronization.htm | full | (c) leader election, PTP versions |
| avb-wiki | Wikipedia, Audio Video Bridging | https://en.wikipedia.org/wiki/Audio_Video_Bridging | part | secondary for IEEE 802.1 and 1722 |
| milan-liaison | Avnu Alliance, Milan presentation to IEEE 802.1, March 2026 | https://www.ieee802.org/1/files/public/docs2026/liaison-AvnuAlliance-ProAVMILAN-0326.pdf | full | (c) scope, discovery, free specification |
| rfc3550 | RFC 3550, RTP | https://www.rfc-editor.org/rfc/rfc3550 | part | (a) time stamps, sequence numbers |
| rfc7273 | RFC 7273, RTP clock source signalling | https://www.rfc-editor.org/rfc/rfc7273 | part | (a) naming the clock |

## Cast and Sonos

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| cast-media | Google Cast, supported media | https://developers.google.com/cast/docs/media | part: audio | (c) formats |
| cast-messages | Google Cast, media messages | https://developers.google.com/cast/docs/media/messages | part | (a) load, queue |
| cast-streaming | Open Screen, Cast Streaming README | https://raw.githubusercontent.com/chromium/openscreen/main/cast/streaming/README.md | full | (a) RTP, offer and answer |
| sonos-formats | Sonos, supported audio formats | https://docs.sonos.com/docs/supported-audio-formats | full | (c) rates and depths |
| ma-sonos | Music Assistant, Sonos | https://www.music-assistant.io/player-support/sonos/ | full | (c)(d) group leader, network trouble |

## DSD, MQA and Linux

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| dop | DoP open standard, version 1.1, 2012 | https://dsd-guide.com/dop-open-standard | full | (a) markers, entering and leaving, level when mistaken for PCM |
| dsf | Sony, *DSF File Format Specification*, 1.01 | https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf | part: data chunk | (a) bit order |
| alsa-asound | Linux, `asound.h` | https://raw.githubusercontent.com/torvalds/linux/master/include/uapi/sound/asound.h | part | (a) five DSD formats |
| alsa-pcm-misc | Linux, `pcm_misc.c` | https://raw.githubusercontent.com/torvalds/linux/master/sound/core/pcm_misc.c | part | (a) silence of each format |
| linux-quirks | Linux, USB audio `quirks.c` | https://raw.githubusercontent.com/torvalds/linux/master/sound/usb/quirks.c | part | (a) DACs with DSD, by list |
| mqa-wiki | Wikipedia, Master Quality Authenticated | https://en.wikipedia.org/wiki/Master_Quality_Authenticated | full | secondary |

## Internet and kernel

| Key | Document | URL | Read | Class; what it gave |
| --- | --- | --- | --- | --- |
| rfc9110 | RFC 9110, HTTP Semantics | https://www.rfc-editor.org/rfc/rfc9110 | part: ranges | (a) seeking |
| rfc8881 | RFC 8881, NFS 4.1 | https://www.rfc-editor.org/rfc/rfc8881 | grep | (a) reading files |
| rfc6763 | RFC 6763, DNS-SD | https://www.rfc-editor.org/rfc/rfc6763 | part: §6 | (a) TXT records |
| rfc6335 | RFC 6335, service names and ports | https://www.rfc-editor.org/rfc/rfc6335 | part | (a) registration |
| rfc6298 | RFC 6298, TCP's retransmission timer | https://www.rfc-editor.org/rfc/rfc6298 | full | (a) 1 s recommended minimum |
| rfc8985 | RFC 8985, RACK-TLP | https://www.rfc-editor.org/rfc/rfc8985 | part: §7 | (a) tail loss probe |
| linux-tcp-h | Linux, `tcp.h` | https://raw.githubusercontent.com/torvalds/linux/master/include/net/tcp.h | part | (a) 200 ms constants |
| ip-sysctl | Linux, IP sysctl documentation | https://raw.githubusercontent.com/torvalds/linux/master/Documentation/networking/ip-sysctl.rst | part | (a) rto_min, slow start after idle |
| ip-route | ip-route(8) | https://man7.org/linux/man-pages/man8/ip-route.8.html | part | (a) rto_min for a route |

## Patents

Status as shown by Google Patents on the day of reading; it calls the status an assumption, not a legal conclusion.

| Patent | URL | Read |
| --- | --- | --- |
| US 8,234,395 B2, Sonos | https://patents.google.com/patent/US8234395B2/en | part: summary, claims by search, status |
| US 8,020,023 B2, Sonos | https://patents.google.com/patent/US8020023B2/en | part: summary, claims by search, status |
| US 8,588,949 B2, Sonos | https://patents.google.com/patent/US8588949B2/en | part: summary, status |
| US 7,747,725 B2, Audinate | see [patents](../engineering/patents.md) | there |
