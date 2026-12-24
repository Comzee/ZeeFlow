# Raw Ethernet and IPv6 link-local transport

## What is established

**EtherTypes.**
- IEEE reserves **0x88B5** and **0x88B6** as "IEEE Std 802 – Local Experimental" EtherTypes
  [E1-iana-ieee-802-numbers]. RFC 9542: "[IEEE802_OandA] specifies two EtherTypes for local, experimental use: 0x88B5
  and 0x88B6" [E1-rfc9542]. Linux names the first one `ETH_P_802_EX1` [E1-linux-if_ether].
- For comparison: AVTP/IEEE 1722 is **0x22F0** (`ETH_P_TSN`), PTP 0x88F7, IPv6 0x86DD and the 802.1Q tag 0x8100
  [E1-linux-if_ether; E1-iana-ieee-802-numbers].
- *Inference:* the local experimental EtherTypes are the correct choice for a private, single-segment protocol.
  Bridges forward unicast frames regardless of EtherType. Nothing here guarantees uniqueness, so carry a magic number
  and version in the payload.

**AF_PACKET.**
- Packet sockets carry raw L2 frames (`SOCK_RAW`) or frames without the link header (`SOCK_DGRAM`) [E1-man-packet7].
- `PACKET_MMAP` maps a ring of frames that are grouped into blocks. `tp_block_size` must be a multiple of PAGE_SIZE,
  and `tp_frame_nr = frames_per_block · tp_block_nr` [E1-kernel-packet_mmap].
- TPACKET_V3 makes the RX ring *block-based*: "Read/poll is at a block-level (as opposed to packet-level)", with a
  block retire timeout (`tp_retire_blk_tov`, "timeout in msecs") [E1-kernel-packet_mmap; E1-linux-if_packet].
  *Inference:* at about 4–8k packets/s a large V3 block wakes user space only when the block is full or the
  millisecond-granular timer fires. For per-packet wake-ups use TPACKET_V2, or V3 with blocks of about one packet.
- The V3 TX ring "is conceptually similar to TPACKET_V2" and requires `tp_next_offset = 0`
  [E1-kernel-packet_mmap].
- `PACKET_QDISC_BYPASS` (since 3.14) hands frames straight to the driver. "packet are not buffered, tc disciplines
  are ignored, increased loss can occur and such packets are also not visible to other PF_PACKET sockets"
  [E1-kernel-packet_mmap; E1-man-packet7]. *Implication:* lower and steadier send latency, but `ENOBUFS`/drops when
  the TX queue is full, and no qdisc pacing is available.
- `PACKET_TIMESTAMP` can return hardware timestamps (`SOF_TIMESTAMPING_RAW_HARDWARE`) in the ring headers
  [E1-kernel-packet_mmap].

**Sender pacing in the kernel.**
- The ETF qdisc ("Earliest TxTime First") sends each packet at the time attached through `SO_TXTIME`/`SCM_TXTIME`. It
  drops packets whose txtime has passed, and `delta` sets how early it wakes [E1-man-tc-etf].
- The CBS qdisc implements 802.1Qav credit shaping [E1-man-tc-cbs]:
  - `sendslope = idleslope − port_rate`;
  - `hicredit = max_interference_size · idleslope/port_rate`;
  - `locredit = max_frame_size · sendslope/port_rate`;
  - idleslope counts the whole frame plus 20 B of L1 overhead.

**AF_XDP.**
- An AF_XDP socket needs an XDP program and an XSKMAP. It runs in `XDP_SKB` (generic, copy) mode on any device and
  in `XDP_DRV` mode where the driver supports XDP. Zero-copy (`XDP_ZEROCOPY`) needs driver support, and
  `XDP_USE_NEED_WAKEUP` lowers syscall load [E1-kernel-af_xdp].
- Since TX metadata support, `XDP_TXMD_FLAGS_LAUNCH_TIME` requests hardware launch time on the PTP hardware clock.
  The driver queue stays FIFO: "a packet with a launch time request will block other packets in the same Tx Queue
  until it is sent" [E1-kernel-xsk-tx-metadata].
- **Receiver reality:** the CM4's GENET driver has *no XDP support* in mainline, nor in the Raspberry Pi 6.12.y and
  6.18.y branches (no `xdp` symbol in the source), and neither does the USB `lan78xx` driver
  [E1-linux-bcmgenet-c; E1-rpi-linux-6.18-bcmgenet]. AF_XDP on the receivers would therefore be generic-mode copy
  only. AF_PACKET or a kernel driver of your own is the realistic route there.

**UDP over IPv6 link-local.**
- Link-local unicast is `fe80::/10` with a 54-bit zero field and a 64-bit interface ID [E1-rfc4291].
- Zones: the text form is `<address>%<zone_id>` [E1-rfc4007 §11]. On Linux, `sin6_scope_id` holds the interface
  index and is "supported only for link-local addresses". `bind` returns `ENODEV` for an invalid scope ID
  [E1-man-ipv6-7; E1-rfc3493].
- Neighbour Discovery constants [E1-rfc4861]: `REACHABLE_TIME` 30 000 ms, `RETRANS_TIMER` 1 000 ms,
  `DELAY_FIRST_PROBE_TIME` 5 s, `MAX_UNICAST_SOLICIT` 3, `MAX_MULTICAST_SOLICIT` 3. `MSG_CONFIRM` tells the link layer
  that forward progress happened, which suppresses re-probing. It is "Valid only on SOCK_DGRAM and SOCK_RAW sockets
  and currently implemented only for IPv4 and IPv6" [E1-man-send2].
- Duplicate Address Detection uses `DupAddrDetectTransmits` probes spaced `RetransTimer` apart [E1-rfc4862].
  *Inference:* with the defaults (1 probe, 1 s) a freshly configured link-local address stays tentative for about
  1 s after link-up, and binding to it fails until then. Wait for it, or disable or optimise DAD on the dedicated
  link.
- "Unlike IPv4 ... the UDP checksum is not optional" in IPv6. A zero checksum must be discarded, with an exception
  only for tunnel protocols [E1-rfc8200 §8.1].
- The IPv6 minimum link MTU is 1280 octets [E1-rfc8200]. Packets larger than 65 535 B need jumbograms [E1-rfc2675],
  which is irrelevant here.

**Hardware limits of Raspberry Pi receivers.**
- The CM4 has a BCM54210PE gigabit PHY ("IEEE 1588-2008 compliant", with SYNC_IN/SYNC_OUT pins) and **one USB 2.0
  port** [E1-rpi-cm4-datasheet]. Its GENET MAC sets the maximum frame length to
  `ETH_DATA_LEN + ETH_HLEN + VLAN_HLEN + 6 (BRCM tag) + FCS + 8`, uses fixed 2048-byte RX buffers and sets no
  `max_mtu`, so the **MTU is capped at 1500** in mainline and in the Raspberry Pi kernels
  [E1-linux-bcmgenet-h; E1-linux-bcmgenet-c; E1-rpi-linux-6.18-bcmgenet].
- A patch series "net: bcmgenet: support larger MTUs" was at v8 in November 2026 and is not merged (search result,
  patchew).
- The CM3+ has no Ethernet MAC at all, only "1x USB2 HOST/OTG" [E1-rpi-cm3plus-datasheet]. Its Ethernet must be a
  USB chip on the carrier, sharing that one USB 2.0 port with the USB audio interface. The `lan78xx` driver allows
  MTU up to 9000 [E1-linux-lan78xx].
- Mainline has a PHY PTP driver that covers `PHY_ID_BCM54210E` [E1-linux-bcm-phy-ptp]. Whether a given CM4
  kernel gives hardware timestamps is an open question.

**Sequence numbers, ARQ and feedback (reference: RTP).**
- RTP header (12 B): 16-bit sequence number, 32-bit timestamp and SSRC [E1-rfc3550].
- RTP/AVPF Generic NACK carries a 16-bit PID (the lost sequence number) plus a 16-bit BLP bitmap of the next 16
  packets. "the sender MUST NOT assume that a receiver has received a packet because its bit mask was set to 0"
  [E1-rfc4585 §6.2.1].
- RTP retransmission (RFC 4588) sends repairs as a separate stream (session- or SSRC-multiplexed), each carrying the
  **OSN** (original sequence number). `rtx-time` is how long the sender keeps packets for resend. The receiver may
  NACK the same packet again ("multiple retransmissions") after "a timer ... based on the observed round-trip time".
  "NACKs MUST be sent only for the original RTP stream" [E1-rfc4588].

**Reference packet formats.**
- **AVTP stream header (IEEE 1722-2016), 24 bytes before the payload** [E1-libavtp-avtp-h; E1-libavtp-aaf-src]:

| Word | Bits (MSB first) |
|---|---|
| 0 | subtype 8 · sv 1 · version 3 · mr 1 · rsv 2 · tv 1 · sequence_num **8** · rsv 7 · tu 1 |
| 1–2 | stream_id 64 |
| 3 | avtp_timestamp 32 (gPTP ns mod 2³², presentation time) |
| 4 (AAF) | format 8 · nsr 4 · rsv 2 · channels_per_frame 10 · bit_depth 8 |
| 5 (AAF) | stream_data_length 16 · rsv 3 · sp 1 · evt 4 · rsv 8 |

  AAF formats: user 0x00, float32 0x01, int32 0x02, int24 0x03, int16 0x04, AES3-32 0x05. NSR codes run from user
  0x00 up to **192 kHz (0x09)** and 24 kHz (0x0A), so **705.6/768 kHz can only be "user"** [E1-libavtp-aaf-src].
  Milan's standard format is AAF PCM 32-bit with 1–8 channels and "NS = 6 for SR = 48 kHz, NS = 12 for SR = 96 kHz,
  NS = 24 for SR = 192 kHz", one timestamp per PDU, SR Class A [E1-avnu-milan-formats-2.1]: an exact 125 µs packet
  time.
- **AES67:**
  - Transport is RTP/UDP/IPv4 with L16/L24 (RFC 3551/3190) and PTPv2 (the AES67 media profile).
  - Required: 48 kHz and 1 ms packet time (48 samples per channel per packet), 1–8 channels.
  - Optional: 125 µs, 250 µs, 333 µs and 4 ms (PICS form) [E1-aes67-2018-pics; E1-aes67-practical-guide].
  - At 125 µs a packet holds 6 samples at 48 kHz or 44.1 kHz (stated as "EXACT packet time") and 12 at 96 kHz
    [E1-aims-aes67-101].
  - Overhead is 20 + 8 + 12 = 40 B (IP+UDP+RTP), leaving "0 to 1460 bytes available for RTP payload data per packet"
    at MTU 1500 [E1-aims-aes67-101; E1-ravenna-aoip-transport-sync].
  - SDP example: `a=rtpmap:98 L24/48000/8`, `a=ptime:1`, `a=ts-refclk:ptp=IEEE1588-2008:…:0`,
    `a=mediaclk:direct=0` [E1-aims-aes67-101].
  - The receiver's link offset "must be large enough to cover the original packet time plus any jitter"
    [E1-aes67-practical-guide].
  - The PICS form also lists transmitter "Packet spacing: strict / loose" and receiver "Jitter buffer: small / large"
    [E1-aes67-2018-pics].

**AVB bandwidth rule.** Class A and Class B together may not exceed 75 % of a link. Default PCP was 5 for Class A and
4 for Class B in the 2007 assumptions [E1-ieee802-avb-assumptions-2007]. Linux TSN examples map SR Class A to
priority 3 [E1-tsn-docs-qdiscs].

## Formulas

```
Audio byte rate:   R = fs · channels · bytes_per_sample
Frames per packet: N = floor((P − H) / (channels · bytes_per_sample))     P = UDP/L2 payload, H = app header
Packet rate:       f_pkt = fs / N          Packet interval T_p = N / fs
On-wire bytes per packet (untagged):
   W = max(P + L3 + 14 + 4, 64) + 7 + 1 + 12      L3 = 0 (raw L2), 48 (IPv6+UDP), 28 (IPv4+UDP); +4 per VLAN tag
Wire rate:         R_wire = f_pkt · W · 8
Exact-count periods: N_int(t) = fs·t is an integer when t is a multiple of 1e6/gcd(fs, 1e6) µs
   705.6 kHz → 625 µs (441 frames);  768 kHz → 125 µs (96 frames)
Common integer packet rate for both families: N must divide gcd(705600, 768000) = 4800

Frame error rate from BER: FER = 1 − (1 − BER)^(8·W)
ARQ minimum buffer (n resend attempts, detection after k packet intervals, NACK→repair round trip R, arrival jitter J):
   B_min ≈ n·(k·T_p + R) + T_p + J
Residual loss with independent losses p and n resends: p^(n+1)
Sequence wrap time: 2^bits / f_pkt
CBS (802.1Qav): sendslope = idleslope − port_rate; hicredit = max_interference·idleslope/port_rate;
                locredit = max_frame·sendslope/port_rate
```

## Numbers

**Audio byte rates (computed here):**

| Format | 705.6 kHz | 768 kHz |
|---|---|---|
| Stereo 32-bit container (8 B/frame) | 5 644 800 B/s = 45.158 Mb/s | 6 144 000 B/s = 49.152 Mb/s |
| Stereo 24-bit packed (6 B/frame) | 4 233 600 B/s = 33.869 Mb/s | 4 608 000 B/s = 36.864 Mb/s |

**Per-packet overheads.**
- Ethernet: header 14 + FCS 4, plus L1 overhead (preamble 7 + SFD 1 + IFG 12 = 20).
- 802.1Q tag: +4.
- IPv6 40 + UDP 8 = 48. IPv4 + UDP = 28.
- RTP: 12. AVTP stream header: 24.
- Maximum payloads at MTU 1500: **1452 B for IPv6/UDP**, 1472 B for IPv4/UDP, 1500 B for raw L2.
- At MTU 9000: 8952 / 8972 / 9000 B.
- **A 1472-byte payload over IPv6 makes a 1520-byte IP packet, which does not fit MTU 1500. An 8972-byte payload over
  IPv6 does not fit MTU 9000.** The 1472 and 8972 figures are IPv4 numbers.

**Frame sizing at 32-bit stereo (8 B/frame), app header 0 / 16 B, untagged, computed here.**

| Payload P | Transport | N frames (H=0/16) | f_pkt at 705.6k (H=0) | f_pkt at 768k (H=0) | Wire Mb/s at 768k (H=0) | 100M load | 1G load |
|---|---|---|---|---|---|---|---|
| 1024 | raw L2 | 128 / 126 | 5512.5 | 6000.0 | 50.98 | 51.0 % | 5.10 % |
| 1024 | IPv6/UDP | 128 / 126 | 5512.5 | 6000.0 | 53.28 | 53.3 % | 5.33 % |
| 1452 | raw L2 | 181 / 179 | 3898.3 | 4243.1 | 50.58 | 50.6 % | 5.06 % |
| 1452 | IPv6/UDP (MTU 1500) | 181 / 179 | 3898.3 | 4243.1 | 52.21 | 52.2 % | 5.22 % |
| 1472 | raw L2 | 184 / 182 | 3834.8 | 4173.9 | 50.42 | 50.4 % | 5.04 % |
| 1472 | IPv6/UDP (**needs MTU 1520**) | 184 / 182 | 3834.8 | 4173.9 | 52.02 | 52.0 % | 5.20 % |
| 4096 | raw L2 (jumbo) | 512 / 510 | 1378.1 | 1500.0 | 49.61 | 49.6 % | 4.96 % |
| 4096 | IPv6/UDP (jumbo) | 512 / 510 | 1378.1 | 1500.0 | 50.18 | 50.2 % | 5.02 % |
| 8972 | raw L2 (MTU 9000) | 1121 / 1119 | 629.4 | 685.1 | 49.38 | 49.4 % | 4.94 % |
| 8972 | IPv6/UDP (**needs MTU 9020**) | 1121 / 1119 | 629.4 | 685.1 | 49.65 | 49.6 % | 4.97 % |

At 705.6 kHz every wire rate is about 8.1 % lower; for example 1452 B IPv6/UDP gives 47.97 Mb/s. Payload efficiency
(audio bytes over wire bytes) is about 92 % for 1024 B over IPv6, 94 % for 1452 B, 98 % for 4096 B and 99 % for
8972 B. With 24-bit packing (6 B/frame) the 768k wire rate drops to about 37–40 Mb/s; for example 1452 B IPv6/UDP
carries 242 frames at 3173.6 packets/s, 39.05 Mb/s. **Any 32-bit-stereo 705.6k/768k stream uses 45–54 % of a 100 Mb/s
link**, so the link must be gigabit, or AVB-style 75 % budgets are approached once feedback, resends and other traffic
share it.

**Packet sizes that give an integer packet rate in both families (8 B/frame, computed here).** N must divide 4800:

| N frames | Bytes | 705.6k: packets/s (T_p) | 768k: packets/s (T_p) |
|---|---|---|---|
| 80 | 640 | 8820 (113.4 µs) | 9600 (104.2 µs) |
| 96 | 768 | 7350 (136.1 µs) | **8000 (125.0 µs)** |
| 100 | 800 | 7056 (141.7 µs) | 7680 (130.2 µs) |
| 120 | 960 | 5880 (170.1 µs) | 6400 (156.3 µs) |
| 150 | 1200 | 4704 (212.6 µs) | 5120 (195.3 µs) |
| 160 | 1280 | 4410 (226.8 µs) | 4800 (208.3 µs) |

Integer frame counts per time: at 768 kHz, 96 frames per 125 µs and 768 per ms. At 705.6 kHz, 88.2 per 125 µs and
705.6 per ms (non-integer), 441 per 625 µs, 3528 per 5 ms. The UAC2 high-speed stage behind the receiver carries
88.2 frames per microframe on average at 705.6k (packets alternate 88/89, 705.6 B average) and exactly 96 frames
(768 B) at 768k.

**Serialization (computed here):** a 1538 B wire frame takes 12.3 µs at 1 Gb/s and 123 µs at 100 Mb/s. At 100 Mb/s
that is comparable to the packet interval itself. A minimum frame (84 B on the wire) takes 0.67 µs at 1 Gb/s.

**Loss and ARQ (computed here).**
- IEEE 802.3 PHY clauses specify receive BER of at most 10⁻¹⁰. This appears across 802.3 clause texts in search
  snippets; the standard was not read.
- At BER 10⁻¹⁰ a 1538 B frame has FER 1.23×10⁻⁶. At 4243 packets/s that is 18.8 losses per hour, about one every
  192 s.
- At BER 10⁻¹² the same frame has FER 1.23×10⁻⁸: 0.19 per hour, about one every 5.3 h.
- *Inference:* a healthy short gigabit link usually does far better than the spec limit. Receiver overruns (late
  wake-ups, full rings) are the likelier loss source, and those come in bursts, not independently.

Minimum buffer for resend (model above, J = 0):

| T_p | R | k | 1 attempt | 2 attempts | 3 attempts |
|---|---|---|---|---|---|
| 166.7 µs (1024 B at 768k) | 100 µs | 1 | 0.43 ms | 0.70 ms | 0.97 ms |
| 235.7 µs (1452 B at 768k) | 250 µs | 1 | 0.72 ms | 1.21 ms | 1.69 ms |
| 235.7 µs | 250 µs | 2 | 0.96 ms | 1.68 ms | 2.40 ms |
| 666.7 µs (4096 B at 768k) | 250 µs | 1 | 1.58 ms | 2.50 ms | 3.42 ms |

Residual loss for independent p = 10⁻⁴: 10⁻⁸ after one resend and 10⁻¹² after two. *Observation:* larger packets
lengthen the detection term (k·T_p), so for low latency smaller packets with fast NACKs beat jumbo frames.

**Sequence-number wrap (computed here):**

| Sequence width | 4243 packets/s | 8000 packets/s |
|---|---|---|
| 8-bit (AVTP) | 60 ms | 32 ms |
| 16-bit (RTP) | 15.4 s | 8.2 s |
| 32-bit | 11.7 days | 6.2 days |

A 32-bit RTP timestamp at fs wraps after 5592 s (768k) or 6087 s (705.6k).

**CBS example from the man page:** idleslope 20 Mb/s on a 1 Gb/s port with 1500 B interference gives sendslope
−980000 kb/s, hicredit 30 and locredit −1470 [E1-man-tc-cbs].

## Go-back-N vs selective resend, and flow control

- **Go-back-N** resends everything from the lost packet on. With a 2 ms window at about 4.2k packets/s that is about
  8–9 packets, so the wire rate briefly doubles. On gigabit that is harmless. On 100 Mb/s at 50 % load it overruns the
  link. **Selective repeat** costs only a sequence-indexed ring at the receiver, which a jitter buffer already is.
  *Inference:* use selective repeat.
- **Feedback message design.** RFC 4585's (PID, BLP) pair is a compact loss report. A *status* report that carries
  the highest contiguous sequence plus a 32/64-bit loss bitmap is idempotent. It can be repeated every feedback period,
  so a lost NACK costs one period instead of a timeout. This is a design suggestion by analogy with RTCP receiver
  reports and Generic NACK.
- **Flow control.** There are two classic forms:
  - *rate-based*: the receiver reports a rate ratio or fill error and the sender changes its pacing (USB async
    feedback, [clocking models](clocking-models.md));
  - *credit-based*: the receiver grants "may send through sequence X", as in TCP's receive window, which makes overflow
    impossible.

  *Inference:* combine them. The rate loop sets steady-state pacing; a credit limit (the window derived from buffer
  space) caps bursts, resends and catch-up after a stall.
- **Header contents for an audio protocol (inference, from the reference designs).**
  - magic/version;
  - stream or session ID;
  - a 32-bit sequence number (AVTP's 8 bits are too short for a resend window measured in packets plus reboot
    detection);
  - a 64-bit absolute frame index of the first frame in the packet, which makes gaps, resends and restarts exact
    without timestamp arithmetic;
  - flags: format, last packet, resend;
  - optionally the sender's send timestamp, for RTT and arrival-jitter statistics.

  That is 16–24 B, about the size of the AVTP header.

## What it means for a build

- **MTU 1500 on the CM4 is a hard limit** with today's drivers. Design for at most 1452 B (IPv6/UDP) or at most
  1500 B (raw L2) payloads. Do not plan jumbo frames for the CM4 path. 1472 B is not valid over IPv6.
- Prefer about 125–240 µs packets: 96–181 frames at 32-bit stereo. N = 96 at 768k gives exactly 8000 packets/s, one
  packet per USB microframe. N = 160 is an integer packet rate in both families (4410 / 4800 packets/s). These choices
  keep ARQ detection short and the buffer around 1–2 ms with two resend attempts.
- Raw L2 on 0x88B5 saves 48 B per packet (about 3 % of wire rate at 1452 B payloads: 50.6 vs 52.2 Mb/s at 768k) and avoids ND, DAD and checksums. IPv6
  link-local UDP gets socket APIs, routing-free addressing and `sin6_scope_id` (always set the ifindex). If IPv6 is
  used:
  - add a static neighbour entry or send `MSG_CONFIRM` to avoid ND probes;
  - handle the tentative-address window after link-up;
  - remember the UDP checksum is mandatory.
- On the receivers use AF_PACKET with TPACKET_V2 (or a kernel driver), not AF_XDP: neither NIC driver has XDP.
  Avoid large TPACKET_V3 blocks, whose millisecond retire timer adds latency.
- On the sender, pace with an absolute-time schedule (`clock_nanosleep` TIMER_ABSTIME, or `SO_TXTIME` + ETF where
  available). Use `PACKET_QDISC_BYPASS` only together with explicit handling of `ENOBUFS`.
- Use selective resend driven by a periodic, idempotent status message that carries the highest contiguous sequence,
  a loss bitmap, the fill level or frames consumed, and a credit limit. Use 32-bit sequence numbers and a 64-bit
  frame index.
- Turn EEE off and use gigabit on both ends. A 100 Mb/s link carries 45–54 % of its capacity for the audio alone and
  serialises a full frame in 123 µs.
