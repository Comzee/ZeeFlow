# The systems, one paragraph each

What it is, and the one thing worth learning from it. Buffers, clocks, formats and licences are compared on the other pages.

## Stored music, the DAC sets the pace

**HTTP and NFS pull of a file.** The player reads a file and buffers what it likes. HTTP adds ranges for seeking [rfc9110]; NFS makes the file look local [rfc8881]. Nothing else is needed for a finished file: exact, standard, and debugged by the whole world. *Lesson:* if the audio exists before play, a
special protocol has little to add.

**UPnP AV and OpenHome.** A control point hands an address to the renderer, which fetches the file. OpenHome adds a playlist on the device, and Songcast for several rooms: PCM over UDP, 5 to 10 ms in each message, pushed at the sender's pace [ohm]. Roon's staff name the weakness of UPnP: each renderer decodes a different set of formats, so
apps fall back to the common ones [upnp-critique] (c). *Lesson:* finished samples, not files, make the target simple. More in [our UPnP pages](../../../protocol/upnp/README.md).

**SlimProto** (Squeezebox, Lyrion). A small binary control connection beside an HTTP stream: the server says "fetch this", the player reports events and buffer levels [slimproto]. *Lesson:* a rich status report (buffer, bytes, time, underrun) from a simple device makes faults visible at the server.

**Roon RAAT.** Closed. Its maker describes the principles openly: finished samples from a strong core, the DAC as clock, TCP, 10 s of buffer, logic delivered to the device at run time [raat-kb, raat-aoip, raat-clock]. *Lesson:* deep buffer *and* quick controls, and honesty to the user about every step that changes the samples.

**Signalyst NAA.** The network endpoint of HQPlayer, which computes on one machine and plays on another: the same division as ours. What follows is only what its maker and author say in public. The author confirmed a description of it by a user: flow control runs backwards from DAC to endpoint to player, so with asynchronous USB "clock in the DAC is master of the show" [naa-clock]. He
says that endpoints with some DACs work up to DSD1024 [naa-dsd], that discovery is a multicast question with a unicast answer [naa-discovery], and that a newer version of the protocol helps third parties to implement it [naa-third] (all c). No specification was found. *Lesson:* he sees no particular reason to use it "unless you
need to have 'cable extension' through network instead of USB" [naa-cable]. Distance is the reason for a network endpoint, not sound.

**PulseAudio's network stream.** A desktop sound server that also listens on TCP. The server asks for data by bytes; the client writes [pa-attr, pa-streams]. *Lesson:* the closest relative of ZeeFlow's request, with positions that never wrap and audio that can be replaced before it is heard.

## Several rooms

**Snapcast.** The server cuts the stream into chunks of 20 ms, stamps them, and sends them over TCP; each client plays a chunk at its time plus the common buffer [snapcast-readme, snapserver-conf]. *Lesson:* how little is needed: five or six message types.

**Sendspin.** New, from the Open Home Foundation, "release candidate 2" when read [sendspin-site]. Audio, art, light and controls over one encrypted WebSocket for each device. The most careful open text on the subject: buffer accounting, start times, clock filter and error cases are all written down as rules [sendspin]. It is made for ordinary rates and many
rooms, and changes samples to keep them in step. *Lesson:* read its player chapter before inventing anything.

**AirPlay 1 and 2.** Apple's, unpublished, known through analysis. Version 1 sends RTP over UDP with a sync packet once a second and repairs on request [raop]. Version 2 adds PTP and a "buffered" stream type beside the real-time one, which may arrive faster than it is played [shairport-airplay2, ap2-rtsp]. *Lesson:* even Apple went from live push towards reading ahead.

**Sonos.** Players form groups; one of them gets the music and passes it on [ma-sonos]. The patents describe time-stamped frames and clock comparison ([patents](licences-and-code.md#patents)). *Lesson:* the leader carries the traffic of the whole group, so it should be on a cable.

**Google Cast.** Two things under one name. Normally the device loads a web application and fetches the media itself, like a renderer [cast-media, cast-messages]. "Cast Streaming" sends live audio and video over encrypted RTP, with offer, answer and repair requests [cast-streaming]. How speaker groups keep step is not published, as far as we found.

## Live sound

**RTP and AES67.** RTP gives each packet a number and a time [rfc3550]. AES67 fixes a small common set (48 kHz, 24 bit, 1 ms, PTP) so that studio systems understand each other [aes67-wiki], and RFC 7273 lets a stream say which clock it follows [rfc7273]. *Lesson:* a small mandatory core and optional extras beat a long list of options.

**RAVENNA** is the larger toolbox of which AES67 is one profile, with discovery, redundancy, high rates and DSD [ravenna-cmp].

**Dante** is the most common commercial system on stages: UDP, unicast by default, PTP version 1, 4 to 64 samples in a packet, 1 ms as the typical delay. "Cannot be sent over Wi-Fi", and Energy Efficient Ethernet must be off [dante-admin, dante-latency, dante-clock] (c).

**AVB, TSN and Milan.** Switches reserve bandwidth and guarantee the delay: 2 ms over 7 hops in class A [avb-wiki]. Milan fixes the choices and certifies devices. *Lesson:* a guarantee has to come from every switch on the way; for stored music a buffer is cheaper.

**VBAN.** One UDP packet, a 28-byte header, no handshake [vban]. An afternoon's work to implement, and one learns what it leaves out: no clock, no repair, no refusal.

**Roc.** A toolkit for live audio over bad networks. It adds redundant packets and resamples to follow the sender [roc-features, roc-resampler]. *Lesson:* the choice when delay must be short *and* the network is poor. Neither is our case.

**PipeWire and NetJACK.** PipeWire speaks nearly all of these through modules: RTP, AES67, VBAN, Roc, NetJACK2, AirPlay, PulseAudio [pw-rtp, pw-tunnel]. It is the quickest way to try them on a Linux computer. NetJACK2 makes another computer part of the same audio graph; meant for processing, without Wi-Fi and with no tolerance for loss [netjack1, netjack2].

## The cable replaced

**USB over IP.** The USB requests themselves travel over TCP, so the remote DAC appears as a local device [usbip]. USB audio expects its packets on a strict beat, and there is no buffer made for a network. The seller of a similar product tells users that simple headsets usually work on a LAN, and that finer devices "will probably get artifacts due to network latency" [virtualhere] (c, d).
*Lesson:* cut the chain where a deep buffer fits, not in the middle of a protocol that has a deadline every 125 µs.
