# The feed contract

How a program (the ZeeFlow receiver, MPD's output, `trplay`) gives audio to `zfrelease.ko`. The exact layout and numbers are in
[`include/zfrelease.h`](include/zfrelease.h); these are the rules. They are the same for USB and I2S. A small complete producer to copy
from: [`tools/trplay.c`](tools/trplay.c).

## The device and the mapping

`/dev/zfrelease` exists while the module has a DAC. One program at a time may open it (a second gets `EBUSY`).

- `ZFRELEASE_IOC_INFO` gives the rates and formats offered, the length of the ring mapping, the refill period and the refill CPU.
- Page 0 maps the **control page**, `struct zfrelease_ctl`, read-write.
- From page `ZFRELEASE_RING_PGOFF` the **ring**. Write it in order and **never read it back**: on a Pi 4 it is uncached.

Both mappings stay valid from open to close, across streams. After the START call no system call is needed to deliver audio.

## The ring

Frame numbers count from 0 at each START, in 64 bits, and never wrap. Frame `f` is at byte `(f % (ring_bytes / frame_bytes)) * frame_bytes`.

| Index | Writer | Means |
| --- | --- | --- |
| `wr` | producer | every frame below it is in the ring |
| `queued` | module | frames handed to the hardware |
| `rd`, `rd_ns` | module | frames played (their space is the producer's again), and when `rd` moved |

Always `rd <= queued <= wr <= rd + ring_frames`. The producer writes only frames in `[wr, rd + ring_frames)`. The module cannot see a
violation: it corrupts sound that is already on its way.

## Who runs where

The refill runs alone on `info.refill_cpu`. **The producer must not run on that CPU**, and nobody wakes it: the module does not
wake the producer, the producer does not wake the module. The producer sleeps on time (`clock_nanosleep`, `CLOCK_MONOTONIC`, absolute).

## Ordering

Every field has one writer. Store and load 64-bit fields whole; no atomic read-modify-write. The producer writes the frames, *then* stores
`wr` with release. The module loads it with acquire. The producer loads `rd` and `queued` with acquire.

## Starting

1. While the module is idle, store `wr = 0`. START refuses any other value with `EINVAL`.
2. Call `ZFRELEASE_IOC_START` with rate, format, 2 channels. It sets up the device and sleeps some tens of milliseconds. It raises
   `generation` by one. State: ARMED.
3. Read `generation` (acquire) and store the same number in `generation_seen` (release). Until both agree the module takes `wr` as 0, so
   nothing of an earlier stream can go out.
4. Write frames, publish `wr`.

Sound starts at the first refill where all hold: `wr >= start_frames` (0 means two periods), `now >= start_at_ns` (0 means at once) and,
on USB, a feedback reading is in. State: RUNNING. A change of rate or format is STOP, then START. START when not idle gives `EBUSY`.

## Pacing

Keep `wr - rd` near **four periods** (400 ms). Without room, sleep until `next_refill_ns` and look again; count it in `full_waits`.

The play position between two updates, all in unsigned 64 bits:

```
if rd_ns == 0:  pos = rd                       # nothing of this stream has been played yet
else:           elapsed = clamp(now_ns - rd_ns, 0, 1000000000)
                pos = min(rd + elapsed * fb_q16 / 8192000000, queued)
```

`fb_q16` is frames per 125 µs, with 16 bits after the point. The cap of one second keeps the product far from overflow.

## The rd/rd_ns pair

`rd` and `rd_ns` belong together. The module makes `rd_seq` odd, stores both, and makes it even again. Read them so:

```
loop:
    s1 = load_acquire(rd_seq);  if s1 is odd: start again
    a = load_acquire(rd);  b = load_acquire(rd_ns)
    fence(acquire)
    if load_relaxed(rd_seq) == s1: done          # a and b are one pair
```

Without it the estimate may jump by a whole transfer now and then. `rd` alone, for the room in the ring, needs no pair.

## Too late, too early

- **The producer is late:** the module sends the frames there are and silence for the rest of that transfer, counts `underrun_events` and
  `underrun_frames`, and goes on. No frame is repeated or dropped.
- **The refill itself is late** and the hardware ran empty: `queue_empty`.
- **The producer is early:** it waits. It never writes past `rd + ring_frames`.

## Stopping

`ZFRELEASE_IOC_STOP` with `drain = 0` stops at once and drops what is queued. Closing the file, also by a crash, does the same.

With `drain = 1`:

1. The module takes `W = wr` at the call. Frames written later are not played. State: STOPPING.
2. From ARMED, the start threshold no longer applies, so a very short stream plays too.
3. Everything below `W` is played, the rest of the last transfer is silence, then the module stops and STOP returns 0.
4. The deadline is `(W - rd) / rate + queue + 2 periods + 100 ms`. Past it (a dead DAC) the module stops at once and STOP gives `ETIMEDOUT`.
   Cleaning up comes after that: normally milliseconds, on a DAC that no longer answers up to about 5 s.

Before STOP returns, the final counters and the last feedback are on the control page. A feedback transfer that our own stop cut short
does not count its unplayed part as an error; one that failed counts at least one in `fb_errors`.

**FAILED** means that the DAC is gone, a transfer was refused or the DMA reported an error. Nothing more goes out. A drain then gives `EIO`.
STOP returns the module to idle if the device still answers; if not, STOP gives the error and may be called again.

## Counters

On the control page, reset at each START: `refills`, `refill_late_max_ns`, `underrun_events`, `underrun_frames`, `queue_empty`,
`usb_packet_errors`, `usb_submit_errors`, `fb_errors`. More are in `/sys/class/misc/zfrelease/counters`, one `key value` a line; they can be
read after STOP until the next START.
