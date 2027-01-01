# Buffers, start, pause, seek and loss

## 1. How deep

| System | Buffer at the target | Source |
| --- | --- | --- |
| Dante | 1 ms typical, 0.15 ms at the least | [dante-latency] |
| AES67 | 3 packet times or more; the common packet is 1 ms | [aes67-wiki] |
| VBAN in Voicemeeter | at least 1,536 samples, 32 ms at 48 kHz | [vban], computed |
| PipeWire RTP | 100 ms | [pw-rtp] |
| PipeWire's tunnel to PulseAudio | 200 ms | [pw-tunnel] |
| **ZeeFlow, our receiver** | 300 to 400 ms | [design](../../../protocol/design.md) |
| AirPlay 2, AirPlay 1 | about 0.5 s; 2 to 2.25 s | [shairport-readme] |
| Snapcast | 1 s from capture to sound | [snapserver-conf] |
| PulseAudio, for a player that asks for the most | about 2 s | [pa-latency] |
| Roon | 10 s since 2017, 2.5 s before | [raat-aoip] |
| Squeezelite | 2 MB of file and 3.5 MB of decoded audio: 10 s at 44.1 kHz | [squeezelite-h] |
| Sendspin | what the player offers, in bytes; servers should fill it for stored music | [sendspin] |

Two families. **Live sound** (stage, studio, video) counts milliseconds and needs a good network. **Stored music** can be read ahead, so seconds cost nothing but RAM. Roon gives the reason for 10 s in one
sentence: it "makes RAAT stable on networks that were not installed by professionals, including WiFi networks" [raat-aoip] (c).

PulseAudio's advice points the same way for another reason: choose the *highest* latency that serves the purpose, because fewer wake-ups save power and dropouts. A music player that asks for the maximum is woken about once a second [pa-latency].

## 2. Starting fast with a deep buffer

Depth and start delay are independent, if the source is faster than real time. Roon sends a couple of seconds at full speed, starts, and goes on filling until 10 s are there; sound begins "in a few hundred milliseconds or less"
[raat-aoip] (c). PulseAudio has a separate number for it: `prebuf`, how much must be there before play begins, apart from the target length [pa-attr]. SlimProto has two, one for the compressed and one for the decoded buffer [slimproto].

ZeeFlow v1 allows the same today. The queue's depth is the receiver's decision, and it may begin to play whenever it likes. The host must then really be faster than real time, and must never fill a late answer with silence
([rules for the host](../../../protocol/design.md#what-the-host-must-do-so-that-a-target-may-ask-at-full-speed)).

## 3. Pause, stop, seek, skip

With 10 s in the target, a command that only acts at the host is heard 10 s late. Four answers exist:

| Way | Who | Effect |
| --- | --- | --- |
| **Hold:** the target stops playing and keeps the buffer | Roon ("retain the audio data on the endpoint until you unpause" [raat-aoip]); SlimProto `strm p`; PulseAudio `cork` | pause and resume at once, no traffic |
| **Clear all, go on in the same stream** | Sendspin `stream/clear`; SlimProto `strm f`; PulseAudio `flush` | seek and skip at once |
| **Clear from a given moment** | Sendspin `from_timestamp`; PulseAudio can move its write position back and overwrite | replace a next track that is already loaded, change EQ early, mix in an announcement |
| **Close the connection** | ZeeFlow v1 for an immediate stop | works, but it is also what a crash looks like |

"Clear from a moment" needs a common way to name the moment. Sendspin uses time, PulseAudio a 64-bit byte count that never wraps [pa-streams], Songcast sends the number of the first sample of each message [ohm]. For a system without a
shared clock the sample count is the natural one.

It has a limit: what the sound driver already holds cannot be recalled. Sendspin says so and tells the client to drop the overlap instead.

**Gapless.** Three designs:

- *One endless stream.* The sender joins the tracks: Sendspin, ZeeFlow. Nothing can go wrong at the target. Sendspin forbids an end message between tracks for this reason.
- *Next address in advance.* UPnP's `SetNextAVTransportURI` exists to allow "seamless transitions" [upnp-avt]; support is optional, so gapless depends on both ends.
- *The target asks for the next.* A SlimProto player reports "decoder ready" (`STMd`) while the last track still plays, and the server answers with the next one [slimproto]. It is flexible, but the same report "sometimes (unfortunately)" also means an error.

A change of format in mid-stream is allowed by Sendspin: chunks before the message have the old format, chunks after it the new. ZeeFlow ends the stream and connects again. With a DAC that needs time to change its rate anyway, little is lost.

## 4. Lost packets

| Way | Who | Price |
| --- | --- | --- |
| Nothing: a gap | VBAN, whose text describes no repair; NetJACK2 "cannot tolerate packet loss" [netjack1] | needs a network that never loses |
| Two networks at once | Dante, RAVENNA, Milan | two switches |
| Reserve bandwidth in the switches | AVB, Milan | special switches |
| Extra packets from which lost ones are rebuilt | Roc, with Reed-Solomon or LDPC codes [roc-features] | more traffic and delay; works without a way back |
| Ask again over UDP | AirPlay 1 (packet types 85 and 86 [raop]), Songcast (a "resent" flag [ohm]), Roon before 2017 | your own protocol to write and test |
| **TCP** | ZeeFlow, Snapcast, Sendspin (WebSocket), PulseAudio, HTTP, Roon since 2017 | an uncertain delay |

Roon's change is the best public evidence on UDP against TCP, from people who had built three protocols on UDP. Their report [raat-tcp] (c): both can work; TCP gave more performance and reliability; it reduced the processor load, "primarily by reducing
the context switching overhead associated with 'waking up' for each packet"; and it was easier on poor routers, which are all tested with TCP video. No figures were published.

### Why a repair takes about 200 ms, and what could shorten it

We measured repairs of 203 to 209 ms ([design](../../../protocol/design.md#what-we-measured)). Two timers of Linux have this value:

- **The retransmission timer** never fires sooner than 200 ms (`TCP_RTO_MIN` [linux-tcp-h]). The standard even recommends 1 s [rfc6298].
- **The tail loss probe** is meant to be quicker, about two round trips. But when only *one* segment is unacknowledged, it may add the longest delay of an acknowledgement [rfc8985 §7.2], which Linux also sets to 200 ms.

A loss in the middle of a burst is noticed at once, through the packets behind it. A loss at the **end** is not: nothing follows until the next request. A protocol that sends in bursts has an end ten times a second.

**Measured by us**: host and target in two network namespaces on one PC (Linux 7.0), with the socket options of our sender and receiver and a pace of 8,000,000 bytes/s. Between them a program lost one chosen packet of every tenth answer, 30 in each case. It is the **tail loss probe**, not the
retransmission timer: one probe for each lost last packet, and no timeout.

| From the request to the whole answer: median, longest | 200 ms, Linux's own | 40 ms | 20 ms |
| --- | --- | --- | --- |
| 48 kHz, nothing lost | 6.6, 9.0 ms | 6.8, 9.4 | 6.6, 8.9 |
| 48 kHz, **the last packet lost** | **212, 213** | **51, 52** | 30, 32 |
| 48 kHz, one in the middle lost | 7, 8 | 8, 9 | 7, 8 |
| 192 kHz, nothing lost | 26, 35 | 26, 34 | 26, 34 |
| 192 kHz, **the last packet lost** | **236, 245** | **74, 81** | 53, 58 |
| 192 kHz, probes sent for nothing | 0 | 0 | 14 in 300 answers |

So lower the floor to **40 ms**. Below that the probe is faster than the target's delayed acknowledgement, which Linux sends after 40 ms, and packets go out twice for nothing. On the host, for all connections made afterwards, or for one destination [ip-route, ip-sysctl]:

```sh
sysctl net.ipv4.tcp_rto_min_us=40000                     # Linux 6.11 or later; start the host program after it
ip route replace 192.168.1.50 dev eth0 rto_min 40ms      # or only for the target: its address, the host's network interface
```

Linux also begins slowly after a pause longer than its timeout [ip-sysctl], and with 40 ms the pause between two bursts is one. At 48 and 192 kHz with this pace it made no difference: `net.ipv4.tcp_slow_start_after_idle=0` gave the same times. Not tried: 768 kHz, a real
network with a longer way, Wi-Fi. The floor repairs a loss sooner; [pacing](../../../protocol/design.md#pacing-and-how-to-choose-the-rate) prevents it. Use both.

## 5. Telling the other end

- **Dropouts go back to the host** in Roon, which logs them and stops with a message if there are many [raat-lost]; in SlimProto (`STMo`), and in PulseAudio as a callback. In ZeeFlow the target counts them and nobody hears of it.
- **How full the buffer is** travels in SlimProto's status report, in ZeeFlow's REQUEST, and in PulseAudio's timing data.
- **How close it was** travels nowhere, but Sendspin's players can work it out. Each chunk carries the time that the server still had in hand when it sent it, so the player knows each chunk's true delay. The specification asks for the buffer to be sized from
  the *upper tail* of these delays, not from their mean [sendspin].
