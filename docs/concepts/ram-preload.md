# RAM preload: play with a silent network

`Status: written from documentation, not yet tried`. Our receiver does **not** do this today: it keeps 300 to 400 ms. This page is a
design with checked arithmetic. Figures marked "ours" were measured on our normal, buffered playback.

**Preloading you can run now**, each with its limits on its page: one track copied to a [Raspberry Pi's RAM](../../target/raspberry-pi.md#grade-1-raspberry-pi-os-lite-and-alsa)
(way D, a file copy), the [x86 RAM image](../../target/x86.md#grade-3-ram-only), [`play-whole.sh`](../setups/host-target-one-box.md#way-1-the-whole-track-first)
in one box, and `--preload` of the [reference receiver](../../protocol/reference/README.md), whose DAC is simulated.

**The idea:** the target loads the whole finished track into its RAM, before the start or during the first seconds. Then it plays with no
network traffic. The host may then be busy with anything, or off.

**You want it when** the host is a busy everyday computer, the network is unreliable (Wi-Fi), or you want the fewest events beside the DAC during play. **You do not want it when** you change volume or EQ in the DSP all the time, or your board has 1 GB.
It removes dropouts caused by host and network, and the work of network and disk while the music plays. The output, the kernel's tick and the power supply remain. The effect at the DAC's output is not measured yet ([what matters](what-matters.md)).

## The levels

| Level | In RAM | During play | What it frees |
| --- | --- | --- | --- |
| 0. Normal buffer | 0.1 to 0.5 s on the target | a burst every 100 ms (what we built) | short stalls |
| 1. Large buffer | 5 to 60 s on the target | bursts, as rare as you like | long stalls of host or Wi-Fi |
| 2. Source file on the host | the whole file (what we built) | host still computes, network still busy | disk, internet, streaming service, player |
| 3. **Finished track on the target** | all processed samples | nothing but the output | network and host |
| 4. Next track too | the next one, fetched in a silent gap or during the current one | nothing, then one short load | the wait between tracks |

Level 2 costs little memory: a 5 minute CD-quality track is 53 MB. In a one-box chain, level 3 means: compute the whole track,
then let the DSP cores sleep and only play.

## The arithmetic

Loading time is for a **5 minute** track. MB and GB are decimal. All tables come from [`preload_tables.py`](preload_tables.py); change
its numbers to yours.

| Format, stereo | MB/s | MB per minute | Minutes per GB | 100 Mbit | 300 Mbit, USB 2.0 | 70 MB/s, CM4 | 1 Gbit line |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 44.1k / 16 bit | 0.176 | 10.6 | 94.5 | 4.5 s | 1.5 s | 0.8 s | 0.4 s |
| 96k / 24 | 0.576 | 34.6 | 28.9 | 15 s | 4.9 s | 2.5 s | 1.5 s |
| 192k / 24 | 1.152 | 69.1 | 14.5 | 29 s | 9.8 s | 4.9 s | 2.9 s |
| 352.8k / 32 | 2.822 | 169 | 5.9 | 72 s | 24 s | 12 s | 7.2 s |
| 705.6k / 24 | 4.234 | 254 | 3.9 | 108 s | 36 s | 18 s | 11 s |
| 705.6k / 32 | 5.645 | 339 | 3.0 | 144 s | 48 s | 24 s | 14 s |
| 768k / 24 | 4.608 | 276 | 3.6 | 117 s | 39 s | 20 s | 12 s |
| 768k / 32 | 6.144 | 369 | 2.7 | 157 s | 52 s | 26 s | 16 s |
| DSD64 | 0.706 | 42.3 | 23.6 | 18 s | 6.0 s | 3.0 s | 1.8 s |
| DSD128 | 1.411 | 84.7 | 11.8 | 36 s | 12 s | 6.0 s | 3.6 s |
| DSD256 | 2.822 | 169 | 5.9 | 72 s | 24 s | 12 s | 7.2 s |
| DSD512 | 5.645 | 339 | 3.0 | 144 s | 48 s | 24 s | 14 s |
| DSD1024 | 11.290 | 677 | 1.5 | 288 s | 96 s | 48 s | 29 s |

- **The lines** are the most TCP can carry: 11.8, 35.3 and 117.7 MB/s of audio. 300 Mbit is what Raspberry Pi states as the maximum of the
  [Pi 3B+](https://datasheets.raspberrypi.com/rpi3/raspberry-pi-3-b-plus-product-brief.pdf), whose Ethernet sits on USB 2.0.
- **70 MB/s is ours**: a CM4 received its bursts at 71 to 76 MB/s, the host's answering time included, with the sender limited to 100 MB/s.
- **24 bits in RAM, 32 on the wire**: ZeeFlow v1 always carries 32-bit words, so 44.1k/16 costs 0.353 MB/s on the wire. If the lowest 8
  bits are always zero, the target can store 3 bytes per sample and save a quarter of the RAM. Loading time stays that of the 32-bit row.
- DSD rows are raw DSD. DSD packed as PCM (DoP) needs twice as much in 32-bit words.

**What fits**, with 0.5 GB kept for a small system that itself runs from RAM (a desktop system needs far more):

| Format, stereo | 1 GB board | 2 GB | 4 GB | 8 GB |
| --- | --- | --- | --- | --- |
| 44.1k / 16 | 51 min | 2.5 h | 5.9 h | 12.7 h |
| 192k / 24 | 7.8 min | 23 min | 54 min | 117 min |
| 352.8k / 32, DSD256 | 3.2 min | 9.5 min | 22 min | 48 min |
| 705.6k / 24 | 2.1 min | 6.3 min | 15 min | 32 min |
| 705.6k / 32, DSD512 | 1.6 min | 4.8 min | 11 min | 24 min |
| 768k / 24 | 1.9 min | 5.8 min | 14 min | 29 min |
| 768k / 32 | 1.5 min | 4.4 min | 10 min | 22 min |
| DSD1024 | 0.8 min | 2.4 min | 5.5 min | 12 min |

So: **4 GB for single tracks at the highest PCM rates, 8 GB for comfort.** 2 GB does up to 384k. A track that does not fit falls back to a
sliding window (below), not to an error.

## Start before the load has finished

Waiting for the last byte is safe but slow. You may start as soon as the rest is certain to arrive in time.

- `T` = track length in seconds
- `v` = loading speed as a multiple of real time: the **slowest** of DSP, network and sender limit, divided by the stream's MB/s
- `G` = the longest stall you want to survive, in seconds

```
start when   loaded seconds  >=  max( G,  T - v x (T - G) )
```

If loading is faster than play, a stall right after the start is the worst case, so `G` seconds are enough. If it is slower, the end is the
worst case, and the head start must cover the whole shortfall. Examples for `T` = 300, `G` = 5:

| Case | `v` | Start with | That takes | Network silent from |
| --- | --- | --- | --- | --- |
| 768k/32 at 70 MB/s | 11.4 | 5 s of audio | 0.4 s | 26 s after the request |
| 768k/32 at 100 Mbit | 1.9 | 5 s | 2.6 s | 157 s |
| 768k/32, sender limited to 8 MB/s | 1.3 | 5 s | 3.8 s | 230 s |
| DSP at 0.95 x real time | 0.95 | 20 s | 21 s | 316 s (a stall adds to it) |
| DSP at 0.5 x real time | 0.5 | 153 s | 305 s | 600 s |

Use the slowest speed seen over the last few seconds, not the average. The script checks the rule against a simulated load with the stall
in any place. Want silence from the first note? Then simply wait: `T / v` seconds.

**The DSP is usually the limit.** To fill RAM it must run clearly faster than real time, or offline: render ahead, while the previous track
plays, or keep finished tracks on disk. "Just fast enough to play" never gets ahead.

## What the host may then be

Anything that computes the right samples: a Windows gaming PC, a laptop on Wi-Fi, a shared server. It may be late, uneven or busy. Once the
last frame has arrived it may sleep, restart or be switched off. Two demands remain: the samples must be right, and the
host must never fill a gap with silence (see [what our host does](#what-our-host-does)).

## What must still be clean on the target

Preload removes the network's share and nothing else. On our CM4 at 705.6 kHz the network caused about 84 of
226 interrupts a second; we have not measured the board without them. What remains:

| Remains | Look at |
| --- | --- |
| the output: USB or I2S service, until the last sample | [USB](../../target/usb-output.md), [I2S](../../target/i2s-output.md) |
| the kernel's tick and housekeeping | [tickless](../kernel/tickless.md), [isolation](../kernel/isolation-and-interrupts.md) |
| copying from the store to the output queue: 6 MB/s at most | trivial, but the memory must really be there |
| power supply, ground, the clock beside the DAC | not a software matter |

On boards with the older Pi 3 USB controller the output alone causes 17,000 to 18,000 interrupts a second. A silent network changes nothing
there.

**Memory that is really there:** reserve it all before play and write to every page once; lock it with
[`mlock`](https://man7.org/linux/man-pages/man2/mlock.2.html); no swap (`swapoff -a`). A file in
[tmpfs](https://docs.kernel.org/filesystems/tmpfs.html) is easier to write, but by default tmpfs stops at half of the RAM and can be swapped.

**Switching the link off.** An idle connection is not quite silent: keepalive every 5 s, and the home network's broadcasts. For real
silence, when the track is complete **and the connection closed**:

```sh
ip link set eth0 down      # play; then, a few seconds before the end or on a button:
ip link set eth0 up        # allow some seconds for the link and the address
```

On the Pi 4 and CM4 this frees the network interrupts and closes down the network chip
([driver, `bcmgenet_close`](https://github.com/raspberrypi/linux/blob/rpi-6.12.y/drivers/net/ethernet/broadcom/genet/bcmgenet.c)). While it is
down nobody can reach the target: no SSH, no stop button over the network. So bring it up again **by a timer on the target**, always, and
give the target a button or an infrared remote. The cable still connects the two machines electrically; only unplugging it changes that.

## The hard parts

### Volume and EQ

Audio in RAM has its volume already computed in. A change in the host's DSP reaches only what has not been loaded: on a full preload,
nothing until the next track.

| Where volume lives | With preload | Remarks |
| --- | --- | --- |
| DAC, preamplifier, amplifier | acts at once | works for DSD too; nothing in RAM changes |
| Target, as samples leave RAM | acts at once | one multiplication per sample, a short ramp, then dither to the DAC's word length. PCM only. Adds a little work to the target |
| Host DSP, then reload from the play position | acts after a gap | the host renders again from "now + 1 s"; v1 has no message to replace loaded audio, so it means a new stream and a gap |
| Host DSP, fixed for the track | acts at the next track | enough for level matching: the start level is right, no change during the track |

EQ, room correction and filter changes can only be done in the host: they take effect at the next track, or with a reload. If you tune an
EQ by ear, use level 0 while you do so.

### Pause, seek, stop

- **Pause** is easy: the target sends silence and keeps its place. Nothing times out if the track is complete.
- **Seek** within the loaded part is instant and local: another position in RAM, with a fade of a few ms. Beyond it: wait, or a new
  stream from there.
- **Stop** must reach the target. With the connection gone, closing it cannot be the signal (next section).
- **Position** for the player: the host no longer sees it. Ask the target, or compute it from the start time; clocks 50 ppm apart are
  15 ms off after 5 minutes.

### Gapless albums

| Way | How | Network |
| --- | --- | --- |
| **One stream per album** (simplest) | the host sends tracks of one rate as one stream; the target fills its RAM and refills when half is free | silent most of the time: with 4 GB at 768k/32, a 27 s load every 5 minutes, 91 % silent |
| Two stores | the next track loads during the current one | one load per track, during music |
| In the silent gap | load when nothing plays | only for small formats: 2 s at 70 MB/s is 140 MB, 13 minutes of 44.1k/16 but 23 s of 768k/32 |

For a true gapless join the host must run its filter across the boundary, also when the tracks are loaded separately
([clocks and buffers](clocks-and-buffers.md#gapless-and-changes-of-rate)). At a change of rate family the DAC stops anyway, so loading can be done then.

## Does ZeeFlow v1 allow it?

**For loading and playing: yes, with no change to a single byte.** The receiver pulls, so it can just go on asking until the sender says END.
Checked against the [wire specification](../../protocol/zeeflow-v1.md) and our own sender and receiver:

| Limit in v1 | Effect on preload |
| --- | --- |
| A request asks for at most 3 bursts (300 ms; 1.84 MB at 768k) | about 1,000 requests for 5 minutes; no problem |
| `burst_frames` in READY is always rate / 10 (our sender checks) | leave it; ask for 3 bursts at a time |
| Every request must be answered within 2 s | needs 0.92 MB/s at 768k, far below real time |
| An answer may be **shorter** than the request, but empty only with END | what a slow DSP needs: "here is what is ready" |
| `queue_frames`, `fill_frames` are 32 bit | 93 minutes at 768k; for information only, so cap them |
| Our sender gives up when no request comes for 2 s | with RAM full in mid-stream, ask for a small piece at least every second, or raise this limit in the sender |
| A close without END stops the sound at once | right for a normal stream: never cut the link before END |
| Samples are 32-bit PCM or [DSD](../../protocol/zeeflow-v1.md#dsd) | native DSD up to DSD1024, DoP up to DSD256; not yet played on a DAC |

**Not in v1: control after END.** Once END has come, no message says stop, pause or next. A new connection while RAM is still playing is the target's
to decide: our receiver takes it only once its short queue has played out, and our sender stops trying after 2 s. Volume and control are kept off this wire on purpose. So give the target a small control service of its
own (play, pause, stop, seek, position, volume), and decide what a new stream means while RAM is playing: "load as next" or
"replace". Neither changes the wire format.

### What our receiver would need (not built)

1. **A store** between the network and the output: all of the free RAM, reserved and locked at the start, used as a ring. Today samples go
   straight into the 4 MB ring of the [output module](../../target/timed-release.md), which holds about 0.7 s.
2. **Two threads.** Today one thread reads the network and feeds the ring in turn. A slow answer may take up to 2 s, longer than the ring
   lasts, so loading and feeding must be separate.
3. **The start rule** above, instead of starting at 0.3 s.
4. **After END: close the connection and play on from RAM.** Today it lets the last 0.3 to 0.4 s play out within a limit of about 1.5 s.
5. The control service, and optionally the link switch with its timer.

### What our host does

With `preload = true` for an output ([its README](../../host/engine/crates/zeeflow-host/README.md)), tested with the reference receiver:

1. **It waits instead of filling in silence.** If the receiver asks faster than the DSP delivers, the answer comes up to 1.5 s later, before the receiver would give the stream up.
2. **END after the last track.** All queued tracks of one rate are one stream, and the next stream waits until this one has played.
3. **While the target loads, nothing has been heard:** a stop, another filter or a seek acts at once.
4. **While it plays from memory, v1 has no message for it.** The host refuses a pause, a seek, a new volume or filter with the reason, and after a stop it says how long the target plays on. Turn the sound down at the amplifier.

## Check that it works

| Check | How | Pass |
| --- | --- | --- |
| The track is complete and right | the host logs frames sent and a SHA-256 of them; the target does the same | equal; frames = length x rate |
| The network is silent | on another machine, `tcpdump -ni eth0 host 192.168.1.50`, or on the target `grep eth /proc/interrupts` twice, a minute apart | no audio packets; the counter hardly moves |
| The host does not matter | pull its network cable in mid-track | the music plays to the end |
| Memory holds | `free -m` and `cat /proc/swaps` during play | no swap, some RAM free |
| No underruns | the target's counter | 0 |

## What goes wrong

| Symptom | Cause |
| --- | --- |
| Holes of silence in the music, no underrun counted | the host filled gaps with zeros |
| The target freezes or a program is killed | the store is larger than the free RAM: reserve it at the start, not as you go |
| Music stops when the link goes down | the track was not complete, or the connection was still open |
| The target is never seen again | nothing brought the link back up: use a timer |
| Volume "does nothing" | it is still in the host's DSP |
| Long wait at each start | waiting for the full load: use the start rule, or load the next track early |

## Ask your LLM

- "Read `docs/concepts/ram-preload.md`, `protocol/zeeflow-v1.md` and the receiver in `protocol/reference/`. Its
  `--preload` keeps the track in a list and has no sound device. Replace that by a store reserved and locked at the start, a loading thread, an ALSA playing thread, the
  start rule, and play on after END. Test it with a sender that stalls."
- "Run `docs/concepts/preload_tables.py` with my numbers: a (N) GB board, (rate and format), (measured) MB/s, DSP at (N) x real time.
  Which level should I use, and when may play start?"
- "Write a control service for my target with play, pause, stop, seek, position and volume, for the case that the network link is off during
  play and comes back by a timer."
