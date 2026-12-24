# The ZeeFlow sender

The host's end of [ZeeFlow v1](../../protocol/zeeflow-v1.md): a static C++20 library, `libzfsender.a`, with a plain C interface. It connects to a
target, answers each of the target's requests with audio from your callback, and tells you how the stream ended. It has no clock of its own: the
target's requests set the pace. There is no call for volume, on purpose.

`Status: built and measured by us`: it is the sender behind the [figures of the target chapter](../../target/README.md#what-we-measured-on-grade-3).
DSD is newer: its tests pass over the loopback, but it has **not yet been played on a DAC**.

## Build and test

Linux and a C++20 compiler (`apt install g++`); no other library.

```sh
host/sender/build.sh        # host/sender/build/libzfsender.a
host/sender/test.sh         # tests, exported names, and real streams against the Python reference (python3, libasound2-dev)
```

`CXX=... AR=...` names another compiler, also a cross compiler. `--out DIR` builds elsewhere.

## Try it

[`examples/zf-send.c`](examples/zf-send.c) sends a file of raw samples, about 100 lines, and shows every call:

```sh
cd host/sender
cc -Iinclude -c examples/zf-send.c -o build/zf-send.o && c++ build/zf-send.o build/libzfsender.a -pthread -o build/zf-send
build/zf-send zeeflow:192.168.1.50:18900 192000 music.raw          # add dsd or dop for a file of DSD frames
```

## Use it

[`include/zf_sender.h`](include/zf_sender.h) is the whole interface, 12 functions, with its rules for threads, states and results. In short: create a
sender, open an output on an address, set the format and rate, start. Then `pull` is called for each block, on a thread of its own: hand out samples that are ready in
memory; do not wait, lock or allocate there. The Rust host uses it through [`host/engine/crates/sender`](../engine/crates/sender/README.md).

**DSD**: `ZF_FORMAT_DSD_U32` (native) or `ZF_FORMAT_DOP`, laid out as [the specification](../../protocol/zeeflow-v1.md#dsd) says. `zf_pack_dsd` makes frames from a modulator's bytes. The
library writes the DoP markers itself and puts DSD silence first and last. What you fill in between, in a pause or when nothing is ready, must come from `zf_fill_silence`:
**zeros in DSD are the loudest level there is.** Another format needs a stop and a new start.

**What is heard now**: `zf_output_get_status` gives the pulled bytes and `queued_frames`, what still waits in the target; the difference is the place in the music.

| Setting | Where |
| --- | --- |
| address and pacing rate | the endpoint text, `zeeflow:192.168.1.50:18900?pace=8000000`; [how to choose the rate](../../protocol/design.md#pacing-and-how-to-choose-the-rate) |
| real-time priority, CPU | `zf_output_options`: with `realtime = 1` the stream thread runs SCHED_FIFO 99, and a start that cannot get it fails |
| rights for that | `CAP_SYS_NICE`; and `CAP_NET_ADMIN`, or `net.core.wmem_max` of 2097152 or more, for the send buffer |
| counters | `/tmp/zf-sender-counters.txt` after every start and stream, and one line on stderr |

## What is where

| Path | What |
| --- | --- |
| `src/zeeflow.*` | the wire: messages, socket, the answer loop |
| `src/stream.cpp` | the stream thread: priority, CPU, start, stop, why a stream ended |
| `src/api.cpp`, `src/output.hpp` | the C interface: handles, rules, status, the event thread |
| `src/endpoint.*`, `src/counters.*` | the address text; the counters |
| `fake/` | a recording fake with the same C interface and no network: the host's tests script it. `alloc_count.c` counts what a callback does to the heap |
| `tests/sender_test.cpp` | the library against a scripted receiver on 127.0.0.1 |
| `tests/interop.sh` | noise, as PCM and DSD, through this sender, the [C++ receiver](../../target/receiver/README.md) and the [Python reference](../../protocol/reference/README.md), compared bit for bit |

## Ask your LLM

> Read `host/sender/include/zf_sender.h` and `host/sender/examples/zf-send.c`. Write a program that plays a FLAC file to my target at
> `zeeflow:192.168.1.50:18900`: decode it into memory first, 24-bit samples into the upper 24 bits, and stop cleanly on Ctrl-C.

> Read `protocol/zeeflow-v1.md`, "Pacing" in `protocol/design.md` and `host/sender/README.md`. My target is a (board) with a (network adapter) and I play up to
> (rate). Choose the pacing rate, tell me why, and show me which counters prove that it is right.
