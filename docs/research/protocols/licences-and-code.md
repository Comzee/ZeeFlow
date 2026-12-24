# Licences, patents and code

Not legal advice. Looked up on 2026-12-23.

## What you may build on

| System | Specification | Code to use or study | Licence |
| --- | --- | --- | --- |
| **ZeeFlow** | [here](../../../protocol/zeeflow-v1.md) | sender, receiver, Python reference | MIT |
| UPnP AV | public, free to read | libupnp family, upmpdcli, MPD | mixed: BSD, LGPL, GPL |
| OpenHome | public wiki | ohNet, ohSongcast | [comparison](../../../protocol/comparison.md#the-table) |
| SlimProto | community description; "always check the Perl source code" | Lyrion Music Server; Squeezelite | GPL-2; GPL-3 |
| Snapcast | in its repository | server and client | GPL-3 |
| **Sendspin** | public; Community Specification License 1.0, with a patent licence from every contributor | time filter in C++; SDKs | own licence each |
| Roc | uses IETF standards | toolkit, C library | MPL-2.0; one error-correcting code is under a GPL-like licence [roc-licence] |
| VBAN | public PDF; free to use "as is" for the base protocol, other audio codecs excluded | PipeWire modules | MIT (PipeWire) |
| RTP and its relatives | IETF, free | many | mixed |
| AES67 | sold by the AES | AES67 Linux daemon, on Merging's kernel module | GPL-3; the driver's companion program has its own terms [ravenna-lkm] |
| RAVENNA | operating principles public, "license-free" [ravenna-nut] (c) | as AES67 | as AES67 |
| Milan | free download, no membership needed [milan-liaison]; the IEEE standards below it are sold | libavtp, GStreamer's AVTP plugin | BSD; LGPL |
| USB over IP | in the kernel's documentation | Linux | GPL-2 |
| Google Cast | the control messages are public | `libcast` in Chromium's Open Screen: sender and receiver | BSD-style. A certified receiver needs Google's keys (not checked) |
| AirPlay | **none published** | Shairport Sync, NQPTP: built by analysis; "no assurance that [it] will continue to work" [shairport-readme] | mixed permissive terms, see its LICENSES file; GPL-2 |
| Dante | closed; user and network guides are public | modules and software from Audinate | commercial |
| Roon RAAT | closed; a kit for partner makers | - | by contract |
| Signalyst NAA | no public specification found; its author says a newer version helps others to implement it [naa-third] | the maker's own packages and images | proprietary |
| Sonos | the cloud control API is public; how the players share audio is not, but the patents describe it | SoCo, control only | MIT |

The licence files were looked up in the repositories for Squeezelite, Snapcast, NQPTP, libavtp, Open Screen, SoCo and Shairport Sync; the other names come from the projects' documentation. Check the file before you copy code. GPL code can be studied freely, but copying lines from it into an MIT project is not possible.

## Patents

A public specification does not free you of other people's patents. The ones found, with the status Google Patents shows (which it calls an assumption):

| Patent | Holder | About | Status shown |
| --- | --- | --- | --- |
| US 8,234,395 | Sonos | frames with a time stamp from the source's clock, periodic clock messages, playing speed adjusted to keep step | expired March 2026 |
| US 8,020,023 | Sonos | the distributing device changes the number of samples in time-stamped tasks after information from the playing device | active, to March 2027 |
| US 8,588,949 | Sonos | setting the volume of a group and of its members in one interface | expired |
| US 7,747,725 | Audinate | local media clocks made to follow a network time | see [patents](../engineering/patents.md) |

Sonos's family is large (its first filing is of 2003), and later members have later claims. **What that means here (f):** all of them concern several devices in step, or a network-wide time. A single target that asks for samples when it has room sends no time stamps and joins no group. Who adds several rooms
to a product should have the claims read by a professional.

MQA needs a licence for decoders, not for passing the bits. Opus is said by Sendspin's text to be covered by third-party patents; PCM and FLAC avoid the question.
