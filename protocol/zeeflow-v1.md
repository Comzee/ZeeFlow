# ZeeFlow v1: the specification

ZeeFlow carries finished PCM or DSD audio over a home network from a **sender** (the host, which did the DSP) to a **receiver** (the target
beside the DAC). The receiver asks for audio in portions of 100 ms and the sender answers. That is the whole protocol: four messages, one
TCP connection.

`Status: built and measured by us`: this page was checked line by line against our C++ [sender](../host/sender/README.md) and [receiver](../target/receiver/README.md) and their tests. [DSD](#dsd) is newer: built by us and
tested bit for bit over the loopback and on a simulated sound card, not yet played on a DAC. A small
Python version of both ends is in [`reference/`](reference/). The reasons are in [design.md](design.md).

**Must** marks what the other end relies on. **Should** marks what our implementation does and you want too.

## Basics

- One TCP connection over IPv4 is one stream. The receiver listens on port **18900**; the sender connects.
- All integers are unsigned and **little-endian**. No padding.
- Every message starts with the 4 bytes `5a 46 4c 31` (`ZFL1`) and a 16-bit type.
- A **frame** is one PCM sample, or 32 DSD bits, for each channel: left 32 bits, then right 32 bits, 8 bytes in all.
- A **burst** is `rate / 10` frames, rounded down: 100 ms.
- TCP is a stream of bytes. One message may arrive in many pieces, or two in one piece: always read exactly the number of bytes you need.

```mermaid
sequenceDiagram
    participant S as Sender (host)
    participant R as Receiver (target)
    S->>R: TCP connect, HELLO (rate, channels, format)
    Note over R: opens its output at that rate
    R->>S: READY (OK, burst size, queue size)
    R->>S: REQUEST (first fill: up to 3 bursts)
    S->>R: AUDIO (samples)
    loop whenever the queue has room for a burst, about every 100 ms
        R->>S: REQUEST (1 burst)
        S->>R: AUDIO (samples)
    end
    R->>S: REQUEST
    S->>R: AUDIO + END (the last samples, or none)
    Note over R: plays out its queue
    R->>S: TCP close
```

## The messages

### HELLO, sender to receiver, 32 bytes, once

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 4 | magic | `ZFL1` |
| 4 | 2 | type | 1 |
| 6 | 2 | version | 1 |
| 8 | 4 | rate | frames per second, for example 44100 or 768000 |
| 12 | 2 | channels | 2 |
| 14 | 2 | format | 1 = signed 32-bit little-endian PCM. A 24-bit sample sits in the **upper** 24 bits. DoP is format 1 too<br>2 = [native DSD](#native-dsd-format-2), 32 bits for each channel; rate = DSD rate / 32. A receiver may lack it: status 2 |
| 16 | 16 | reserved | all 0 |

### READY, receiver to sender, 16 bytes, once

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 4 | magic | `ZFL1` |
| 4 | 2 | type | 2 |
| 6 | 2 | status | 0 OK, 1 BUSY, 2 rate or format not supported, 3 output device failed |
| 8 | 4 | burst_frames | with OK exactly `rate / 10` rounded down; otherwise 0 |
| 12 | 4 | queue_frames | how much the receiver's queue holds, in frames; information only |

After any status but OK the receiver closes.

### REQUEST, receiver to sender, 16 bytes

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 4 | magic | `ZFL1` |
| 4 | 2 | type | 3 |
| 6 | 2 | flags | 0 |
| 8 | 4 | frames | how many frames it wants now: 1 to 3 x burst_frames, normally one burst |
| 12 | 4 | fill_frames | how many frames were queued ahead of the play position; information only. A host can show from it what is heard now; it never paces by it |

### AUDIO, sender to receiver, 16 bytes and the samples

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 4 | magic | `ZFL1` |
| 4 | 2 | type | 4 |
| 6 | 2 | flags | bit 0 = END: no more audio follows. All other bits 0 |
| 8 | 4 | frames | frames in this message, at most what the request asked for. 0 only together with END |
| 12 | 4 | reserved | 0 |
| 16 | frames x 8 | samples | left, right, left, right ... |

## The rules

1. **One AUDIO for each REQUEST, in order.** The sender must never send audio nobody asked for.
2. **Short answers are allowed.** An AUDIO may hold fewer frames than were asked for, also without END; at least one, unless it carries END.
   The request is then finished: the sender never sends "the rest". The receiver must queue what came, and ask again for what it still has room
   for. Only the END flag means the end, never a short answer.
3. The receiver may have several requests open at once; the sender must answer them in order. Our receiver keeps one open.
4. The sender must not adjust its speed to a clock of its own. The requests are the clock.
5. The receiver plays the samples unchanged. No message carries volume.
6. If the queue runs dry the receiver plays silence ([in DSD that is not zeros](#dsd-silence-is-not-zero)), counts an underrun and **keeps the connection**.

## How a stream ends

| What happens | The receiver | The sender |
| --- | --- | --- |
| AUDIO with END | plays what it has, closes, listens again | closes its sending side, reads and drops late requests until the receiver closes, 1 s at most, then closes |
| the sender closes without END | goes silent **at once**, drops its queue, listens again | done: this is the emergency stop |
| the user presses stop | as for END | answers the next request with END and 0 frames (DSD: up to 20 ms of silence); if none comes within 1 s it just closes |
| the receiver closes or resets | - | reports "receiver closed" |
| something takes too long, or a malformed message | goes silent at once, closes, listens again | closes |

"At once" matters: old samples that play after a fault are sound nobody asked for, at whatever level they had. END can also be **late**: the stop is heard after the queue
has played out, 0.3 to 0.4 s in our receiver with the timed-release output, up to 0.5 s with ALSA. Close without END when it has to be immediate.

Why the sender waits after END: a program that closes a socket with unread bytes in it makes TCP *reset* the connection, and a reset can
destroy data still on its way (HTTP has the same problem, [RFC 9112, section 9.6](https://www.rfc-editor.org/rfc/rfc9112#section-9.6)).

## Time limits

| Who waits | For | Limit | Then |
| --- | --- | --- | --- |
| sender | the TCP connect; READY | 2 s each | the start failed |
| sender | the next REQUEST, counted from READY or its last answer | 2 s | close |
| sender | the network to take one AUDIO | 2 s | close |
| receiver | the whole HELLO | 2 s | close, no READY |
| receiver | the **whole** AUDIO, header and samples, counted from its REQUEST | 2 s | silence, close |
| receiver | its output device to move at all | 2 s | silence, close |

So both ends run a 2 s limit, one after the other: the receiver's while a request is open, the sender's while none is.

**What this means for a receiver with a full buffer.** In normal play there is room for the next burst every 100 ms and the limit never matters. A
receiver that fills a large buffer and then waits until it is, say, half empty stays silent for over 2 s and **loses its sender**. The same goes for
a pause. So never let the buffer fill completely: keep room for a few bursts, then ask for one small piece at least every second. Or take the
stream to END and be done with the connection. A new connection later is a new stream from wherever the host stands.

## Busy

One stream at a time. A connection that arrives during a stream gets READY with BUSY and is closed; the running stream must not notice.
The sender should then try again every 100 ms for 2 s: the receiver may just be playing out the last track. Send BUSY, then read the
caller's HELLO before closing, for the reset reason above. Our C++ receiver closes at once, which works with a Linux sender; do not copy that.

**Between streams** a receiver has a choice, and a sender must cope with either:

| When the new connection arrives | Our C++ receiver | Reference receiver |
| --- | --- | --- |
| a stream is running (before END) | BUSY | BUSY |
| END came, the queue is still playing out | **no answer yet**: the connection waits, and gets READY OK when the queue is empty (0.3 to 0.5 s, never over 1.5 s) | BUSY |
| the last sender closed without END | takes it at once; the old queue is dropped | the same |
| a preloaded track is playing, its connection closed | does not preload | BUSY until the track is over |

A target that preloads should do better than the last line: accept the connection and load the next track beside the playing one, or replace it. v1
allows both. BUSY for a whole track makes the sender give up after 2 s. If you let a connection wait, stay well under the caller's 2 s.

## State machines

Receiver:

```mermaid
stateDiagram-v2
    [*] --> Listening
    Listening --> Handshake: connection
    Handshake --> Listening: malformed or late HELLO (close), refused (READY 2 or 3, close)
    Handshake --> Asking: READY OK
    Asking --> Reading: room for a burst, send REQUEST
    Reading --> Asking: whole AUDIO, into the queue
    Reading --> Draining: AUDIO with END
    Draining --> Listening: queue played, close
    Asking --> Muted: close, any byte nobody asked for, device fault
    Reading --> Muted: close, 2 s over, malformed AUDIO
    Muted --> Listening: queue dropped, close
```

Sender:

```mermaid
stateDiagram-v2
    [*] --> Connecting
    Connecting --> Connecting: BUSY, wait 100 ms, 2 s in all
    Connecting --> Failed: refused, late, malformed READY
    Connecting --> Waiting: READY OK
    Waiting --> Answering: REQUEST
    Answering --> Waiting: AUDIO sent
    Answering --> Ending: AUDIO with END sent
    Waiting --> Closed: receiver closed, 2 s over, malformed REQUEST
    Ending --> Closed: receiver closed, or 1 s
```

## Malformed messages

There is no error message on the wire: close the connection, count it, log one line.

- **Receiver:** wrong magic or type anywhere; HELLO with another version or a reserved byte that is not 0 (**no READY is sent**); AUDIO
  with an unknown flag, a reserved field that is not 0, more frames than asked for, or 0 frames without END; any byte that arrives while no
  request is open (check this before each REQUEST, or a stray message passes for the next answer).
- **Sender:** wrong magic or type; READY with OK whose burst_frames is not `rate / 10`; REQUEST with flags, with 0 frames, or with more than
  3 bursts.
- A HELLO that is well formed but asks for something you cannot play is not malformed: answer READY with status 2.

Check every size **before** you use it to reserve memory.

## Rates and sizes

Our receiver takes any rate from 8,000 to 1,536,000 that its output accepts; our sender offers 44,100 and 48,000 times 1, 2, 4, 8 or 16.

| Rate | Burst, frames | Burst, bytes | Stream, bytes/s |
| --- | --- | --- | --- |
| 44,100 | 4,410 | 35,280 | 352,800 |
| 96,000 | 9,600 | 76,800 | 768,000 |
| 192,000 | 19,200 | 153,600 | 1,536,000 |
| 384,000 | 38,400 | 307,200 | 3,072,000 |
| 705,600 | 70,560 | 564,480 | 5,644,800 |
| 768,000 | 76,800 | 614,400 | 6,144,000 |

The rates of DSD are in its own chapter, next.

## DSD

DSD is one bit per sample at a very high rate: DSD64 is 64 x 44,100 = 2,822,400 bits per second and channel. ZeeFlow carries it in two ways. No message
changes, and PCM streams stay byte for byte as they were.

| | DoP | Native DSD |
| --- | --- | --- |
| HELLO format | 1: to the protocol it is PCM | 2 |
| DSD bits for each channel in a frame | 16, under a marker | 32 |
| Rate in HELLO | DSD rate / 16 | DSD rate / 32 |
| Receiver | every one, without knowing | must know format 2 |
| DAC | must know DoP | must have a raw DSD format in its driver |

| | DSD64 | DSD128 | DSD256 | DSD512 | DSD1024 |
| --- | --- | --- | --- | --- | --- |
| **DoP**, frames/s | 176,400 | 352,800 | 705,600 | - | - |
| **Native**, frames/s | 88,200 | 176,400 | 352,800 | 705,600 | 1,411,200 |
| Native, bytes/s | 705,600 | 1,411,200 | 2,822,400 | 5,644,800 | 11,289,600 |

**"Rate" here is always frames per second.** Other programs count otherwise: [MPD counts bytes](https://mpd.readthedocs.io/en/stable/user.html), so its DSD512 is 2,822,400.
The same steps exist on 48,000 (DSD64 at 3,072,000: 192,000 as DoP, 96,000 native). A sender offers these rates and no others; a receiver answers
status 2 to any other rate with format 2. Native DSD1024 needs a pacing rate well above its own 11,289,600 or 12,288,000 bytes/s, so the lowest, 8,000,000, will not do.

### Native DSD: format 2

Each channel has 4 bytes in a frame, **in the order of time**. In each byte the **highest bit is the first in time**. A 1 bit is the positive level. So the
bit that plays first is bit 7 of the frame's first byte, and the bit that plays last is bit 0 of the fourth. ALSA calls this `DSD_U32_BE`, the format that Linux
uses for [most of the USB DACs it knows](https://github.com/torvalds/linux/blob/v6.18/sound/usb/quirks.c). ALSA's header names only sizes and byte orders; that the oldest bit is the highest is how
[MPD fills these formats](https://github.com/MusicPlayerDaemon/MPD/blob/master/src/pcm/Dsd32.cxx) and how DoP is defined. **Files differ:** a `.dsf` file usually has the
oldest bit *lowest*, and pads its last block with zeros that are not music ([DSF specification](https://dsd-guide.com/sites/default/files/white-papers/DSFFileFormatSpec_E.pdf), annotations 3 and 4). The sender turns the bits round and cuts the padding off.

A receiver may reorder whole bytes for a device that wants another format (`DSD_U32_LE`, `DSD_U16_BE`, `DSD_U16_LE`, `DSD_U8`); it must never reverse bits, convert to PCM, or play format 2 on
a device opened for PCM.

### DoP: format 1

The [DoP standard 1.1](https://dsd-guide.com/sites/default/files/white-papers/DoP_openStandard_1v1.pdf) packs DSD in 24-bit PCM samples: the marker in the top 8 bits, then 16 DSD bits, the first in time highest. In
a ZeeFlow sample, little-endian, that is: byte 0 = 0, byte 1 = the **later** 8 DSD bits, byte 2 = the **earlier** 8, byte 3 = the marker.

- Both channels carry the same marker in one frame. From frame to frame it takes turns: `05`, `FA`, `05`, `FA`.
- The order must hold through the whole stream: across bursts, short answers, silence and the change from one track to the next. Count frames of the stream, not of a
  message or a track. A stream should begin with `05`.
- Nothing on the way may change a bit: no volume, dither, resampling, mixing or "24-bit" rounding, in the host, the receiver or the card. The standard recommends that a DAC enters DSD
  after 32 right markers and leaves it at the first wrong one, so one changed marker costs at least 32 frames of DSD.
- **Never guess that a DAC knows DoP.** It cannot be asked, so let the user say it. MPD keeps DoP off by default because it ["may be harmful to other
  hardware"](https://mpd.readthedocs.io/en/stable/plugins.html); played as PCM it is a tone at half the frame rate, near 88 kHz for DSD64, at about -27 dBFS (our calculation; the standard says about -34 dB).
- The standard's other markers, `06` and `F9`, spread one DSD channel over two PCM channels. ZeeFlow does not use them.

### DSD silence is not zero

A run of 0 bits is the most negative level there is: a loud thump, and a DC voltage for as long as it lasts. Silence is a pattern with as many ones as zeros: the byte
**`69`**, as in [Linux](https://github.com/torvalds/linux/blob/v6.18/sound/core/pcm_misc.c) for all five DSD formats and in [MPD](https://github.com/MusicPlayerDaemon/MPD/blob/master/src/pcm/Traits.hxx), which explains it: what is left is tones at 352.8 kHz and above, for DSD64. It stands in every place, in native DSD in all 8 bytes, in DoP in the 4 data bytes while the markers go on.

| Where | Who | Must |
| --- | --- | --- |
| first and last | sender | put DSD silence before the music (ours 100 ms) and after it (ours 20 ms), also when the END answers a stop |
| pause, nothing ready | sender | fill with DSD silence |
| the queue runs dry | receiver | play DSD silence, never zeros and never the old buffer again; in DoP go on with the markers |
| END, or a close without END | receiver | stop its device while DSD silence plays |
| PCM to DSD, DSD to PCM, DoP to either, another rate | both | END, a new connection, a new HELLO; the receiver closes its device and opens it again in between |

Why so much care at the edges: some DACs make a noise when DSD just stops, and MPD has an option, [`stop_dsd_silence`](https://mpd.readthedocs.io/en/stable/plugins.html), for them.
[Squeezelite](https://github.com/ralph-irving/squeezelite/blob/master/output.c) can add silence before and after a change between PCM and DSD. And a change is more than another number: for one family of DACs
Linux [turns the interface off, sends a command and waits 20 ms twice](https://github.com/torvalds/linux/blob/v6.18/sound/usb/quirks.c) (`snd_usb_select_mode_quirk`). No source says how much silence every DAC needs; our 100 ms are a choice, not a measurement.

A receiver can tell DoP from PCM as a DAC does, by 32 markers in turn. One that does not look takes DoP for PCM and fills a gap with zeros. A DAC then sees no markers, returns to PCM and plays PCM silence: safe,
perhaps with a click. Our timed-release output does this. Our ALSA output knows DoP by its markers.

## Socket options and pacing

| Option | End | Value |
| --- | --- | --- |
| `TCP_NODELAY` | both | on: a 16-byte REQUEST must leave at once |
| `SO_KEEPALIVE` | both | on; idle 5 s, interval 1 s, 3 probes: a dead machine is noticed in about 8 s |
| `SO_RCVBUF` | receiver | 2 MiB or more, set **before** `listen` |
| `SO_SNDBUF` | sender | 2 MiB or more, set before `connect` |
| `SO_MAX_PACING_RATE` | sender, Linux | the pacing rate, in bytes per second |

On Linux raise `net.core.rmem_max` and `net.core.wmem_max` to 2097152 or more, or the kernel quietly gives less.

**Pacing** spreads a burst instead of sending it at the full speed of the network card. It is not on the wire: the receiver cannot see it
except by arrival times. The rate belongs to each target. Our sender takes 8,000,000 to 125,000,000 bytes/s, 100,000,000 by default, written
in the address: `zeeflow:192.168.1.50:18900?pace=8000000`. It must be well above the stream's own rate, so 8,000,000 is enough up to 768 kHz
but not for native DSD1024. How to choose it: [design.md](design.md#pacing-and-how-to-choose-the-rate).

## Counters

Not on the wire, but keep them: they are how you find a fault later. Both ends: connections, streams, requests, audio messages, frames, bytes,
errors by kind (busy, refused, malformed, late, closed). Receiver: underruns, ends by END and by close, longest and mean time from REQUEST to
the whole AUDIO. Sender: longest time to prepare an answer. In a healthy stream requests = audio messages, and underruns = 0.

## Test vectors

Hex; spaces are only for reading. The reference tests check the same bytes.

| Message | Bytes |
| --- | --- |
| HELLO, 705,600 Hz | `5a464c31 0100 0100 40c40a00 0200 0100 00000000000000000000000000000000` |
| READY, OK, burst 70,560, queue 282,240 | `5a464c31 0200 0000 a0130100 804e0400` |
| READY, BUSY | `5a464c31 0200 0100 00000000 00000000` |
| REQUEST, 70,560 frames, 211,680 queued | `5a464c31 0300 0000 a0130100 e03a0300` |
| AUDIO header, 70,560 frames (564,480 bytes follow) | `5a464c31 0400 0000 a0130100 00000000` |
| AUDIO, END, no samples | `5a464c31 0400 0100 00000000 00000000` |
| HELLO, native DSD64: format 2 at 88,200 | `5a464c31 0100 0100 88580100 0200 0200 00000000000000000000000000000000` |
| AUDIO, END, 1 frame of native DSD: L bits `01 02 03 04`, R `a1 a2 a3 a4`, `01` first in time | `5a464c31 0400 0100 01000000 00000000 01020304 a1a2a3a4` |
| AUDIO, END, the same bits as 2 frames of DoP | `5a464c31 0400 0100 02000000 00000000 00020105 00a2a105 000403fa 00a4a3fa` |
| AUDIO, END, 2 frames: L `0x123456`, R -1, L +1, R lowest (24 bit) | `5a464c31 0400 0100 02000000 00000000 00563412 00ffffff 00010000 00000080` |

## Conformance checklist

Receiver (`ReceiverRules` in the [reference tests](reference/README.md#check-a-receiver-of-your-own) checks most of these over the network):

- [ ] samples reach the output bit for bit, once, in order
- [ ] 100 ms requests in steady play, 1 to 3 whole bursts to fill up, never more than 3
- [ ] END plays out; a close without END is silent at once; both listen again
- [ ] BUSY for a second caller, the running stream unharmed
- [ ] READY 2 for a rate, channel count or format it cannot play; READY 3 if the output fails
- [ ] every case under "Malformed messages" closes the connection, and the next stream works
- [ ] a silent sender, or half an answer, is dropped after 2 s
- [ ] an underrun is silence, is counted, and keeps the connection
- [ ] if it takes format 2: start, underrun, END and close are `69`, never zeros; the device is closed between PCM and DSD

Sender:

- [ ] nothing is sent without a request; exactly one AUDIO for each
- [ ] DSD: silence is `69` first, last and in every gap; DoP markers never break their turn; no volume or dither after the modulator
- [ ] a new rate or format means END, a new connection and a new HELLO
- [ ] stop answers with END; after END it waits for the receiver's close
- [ ] gives up after 2 s without READY or REQUEST; retries BUSY
- [ ] a wrong READY or REQUEST closes the connection
- [ ] the pacing rate is set, and above the stream's rate

## What v1 leaves out, and how a v2 could add it

**First, how to stay compatible.** A v1 receiver closes without READY when the version is not 1 or a reserved byte is set. So a v2 sender tries
version 2, and on such a close connects again as version 1. A v2 receiver that gets version 1 uses only the messages above, unchanged. Keep
HELLO at 32 bytes and take new fields from its reserved bytes. New messages and flags are allowed only after both sides said 2.
Nothing below exists yet.

| Left out | With v1 today | In a v2 |
| --- | --- | --- |
| **Volume** | **absent on purpose, keep it out.** A protocol that cannot set a level cannot make a loud mistake, and every bit stays checkable. Use the host's DSP, the DAC or the amplifier | no change |
| **Security** | none: plain TCP, no password. Anyone who reaches the port can play to your DAC or keep it busy. For a trusted home network only: let the target's firewall accept port 18900 from the host alone, never forward it in the router; between places use a VPN | a shared key in the handshake; TLS costs the target CPU time |
| **Discovery** | type the address, or give the target a fixed one. DNS-SD (Bonjour, Avahi) can announce it with no change to the wire | a registered service name with rates and version in its TXT record |
| **More formats** | 32-bit stereo PCM and DSD only | format numbers for packed 24 bit (a quarter less traffic) and more channels; a refusal that lists what would work |
| **Preload hints** | the receiver may just ask on and on, and learns the length at END ([RAM preload](../docs/concepts/ram-preload.md)) | total frames in HELLO; a stop message that still works after END |
| **Pause** | the host sends silence (ours does), or ends the stream | a "still here" message in place of a request |
| **IPv6** | our code opens IPv4 sockets; the bytes do not depend on it | listen on both; nothing on the wire changes |
