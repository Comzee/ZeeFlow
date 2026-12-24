# Finding devices and controlling them

## 1. Discovery

| System | How | Who connects to whom | Source |
| --- | --- | --- | --- |
| UPnP, OpenHome | its own multicast search (SSDP) | app to device | [our UPnP pages](../../../protocol/upnp/README.md) |
| AirPlay | multicast DNS: `_airplay._tcp`, `_raop._tcp` | sender to device | [airplay-spec] |
| Snapcast | multicast DNS: `_snapcast._tcp` | client to server | [snapserver-conf] |
| Sendspin | multicast DNS, either side may announce; the device announcing is recommended | then server to device | [sendspin] |
| Dante | multicast DNS and DNS-SD | receiver subscribes to a sender's channel | [dante-admin] |
| RAVENNA | multicast DNS and DNS-SD, then RTSP | receiver to sender | [ravenna-nut] |
| AES67 | deliberately none; SIP only for one-to-one | - | [aes67-wiki] |
| Milan | its own layer-2 protocol, IEEE 1722.1 | a controller joins the two | [milan-liaison] |
| SlimProto | one byte as a broadcast to UDP port 3483; the server answers | player to server | [squeezelite-slimproto] |
| NAA | a multicast question, a unicast answer; IPv4 and IPv6 | player to endpoint | [naa-discovery] (c) |
| NetJACK2 | multicast; the master finds the slaves | - | [netjack2] |
| VBAN, Roc, USB over IP | an address typed in (VBAN has a ping service) | sender to receiver | [vban, usbip] |

**It is the part that fails.** The reasons in public support posts repeat themselves [naa-discovery, ma-sonos]: the question leaves through the wrong network interface (a VPN, a second card); a firewall drops the answer; a switch with IGMP snooping does not pass multicast on; the
device asked for the address before it had one. Everything else in these systems uses ordinary connections and works. So: offer discovery, print the address on the target, and accept a typed one.

**What a DNS-SD record should hold** [rfc6763]: a service name, a port and a few `key=value` texts, first a version (`txtvers=1`), ideally under 400 bytes together. It is a hint: Sendspin lets the device's own greeting overrule it when they differ. Service names are registered with IANA, free
of charge, as port numbers are [rfc6335].

## 2. Who holds the queue

| Where | Systems | Consequence |
| --- | --- | --- |
| The app on the phone | plain UPnP AV | close the app and the music ends after the current or next track |
| The server | SlimProto, Roon, Snapcast's sources, ZeeFlow's player | devices stay simple; the server must run |
| The device | OpenHome's playlist; Chromecast after loading; Sonos | apps come and go; every device needs the logic |

OpenHome's list has one detail worth copying anywhere: every entry has a **fixed number of its own**. "Play entry 17" means the same after someone else has inserted a track; "play the fifth" does not, and its documentation advises against it [oh-playlist].

## 3. Volume

Most systems carry volume. ZeeFlow leaves it out on purpose, and nothing read here changes that. Two details matter for those who do carry it:

- Sendspin's scale from 0 to 100 stands for *perceived* loudness, with a stated curve (amplitude = (volume / 100)^1.5), a short ramp against clicks, and mute kept apart from volume. Without a stated curve, 50 % means something else on each device.
- Songcast sends the track's gain as a number beside the samples, and leaves the samples whole [ohm].

## 4. Security

| System | On a home network |
| --- | --- |
| ZeeFlow v1, UPnP, SlimProto, VBAN, USB over IP, AES67 | no encryption or login in the parts read; protect it with the firewall |
| Snapcast | optional user and password [snapcast-binary] |
| AirPlay | encrypted, with pairing in AirPlay 2 [ap2-rtsp] |
| Sendspin | encrypted always (Noise framework); pairing by code gives each pair a key [sendspin] |

Sendspin shows what this costs: about a quarter of its long text deals with encryption and pairing. A shared key typed at both ends would do for one host and one target.

One rule of Sendspin's is good for anything that listens on a home network and speaks HTTP or WebSocket: refuse a request with an `Origin` header, or a web page in somebody's browser can talk to your DAC.

## 5. Growing without breaking

- **Capabilities in the greeting.** SlimProto began with fixed bytes and later added a list of words after them (`MaxSampleRate=…`). Unknown words are ignored. The protocol of the first Squeezeboxes still serves today's players this way.
- **"Same version" is not "can do".** Sendspin demands that a new behaviour be chosen by both ends explicitly. A version number alone does not prove it.
- **Logic delivered at run time.** Roon's devices receive the streaming logic as a script from the core, so that the change from UDP to TCP needed no new firmware [raat-kb, raat-aoip] (c). Clever for a maker with a thousand devices in the field; wrong for a target that is meant to be small and to run nothing foreign.
