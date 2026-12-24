# zeeflow-host: the program

Reads a config, starts the [control server](../control/README.md), the [player core](../core/README.md) and the [sender](../sender/README.md), and waits. One program, no
database. It runs on any Linux PC as an ordinary user, or alone in the [clean VM](../../../vm-image/README.md).

`Status: built by us, not measured`: the tests play FLAC files through the finished program into the
[reference receiver](../../../../protocol/reference/README.md) on one machine. Not yet with a DAC. From 44.1 to
705.6 kHz with everything on it used 6 % of one core of an Intel i9-12900K, loading included (one run of 10 s).

## Build and run

```sh
cd host
sender/build.sh --out /var/tmp/zfsender                                  # the real sender library
cd engine
ZF_SENDER_LIB_DIR=/var/tmp/zfsender cargo build --release -p zeeflow-host
cp crates/zeeflow-host/host.example.toml host.toml                       # change the addresses
target/release/zeeflow-host --config host.toml
curl http://127.0.0.1:18800/v1/info                                      # in a second terminal
```

It says `listening on …`, or why it ended. No target yet? Run `protocol/reference/zeeflow_receiver.py` on the same PC and give its address, `zeeflow:127.0.0.1:18900`.
A [service file](../../../bare-metal.md) starts it with the PC: put this program and its config in `ExecStart`. For one file without shared libraries: `RUSTFLAGS="-C target-feature=+crt-static"` and
`--target x86_64-unknown-linux-gnu`.

## Configure

[`host.example.toml`](host.example.toml) has every key with its default, for an ordinary PC. [`vm.example.toml`](vm.example.toml) is for a machine that does nothing else.
**A key the program does not know stops it**, as does a filter it does not have or a rate the parts cannot do. So a running host does what its config says.

| Section | For |
| --- | --- |
| `[output.<id>]`, one or more | the target's address, highest rate, word length, filter, dither, limiter, lowest, highest and first volume |
| `[control]` | where the player reaches it. As soon as other machines can, a token is required |
| `[source]` | which addresses tracks may come from, and how much RAM they may take |
| `[threads]` | real-time priority, locked memory, processors. All off by default |
| `[host]` | name, the first output, the buffer, the state file |

Filter and dither in the config are the start. In the player you can choose others for each output from everything in `parts()` in [`lib.rs`](src/lib.rs), and how high to
upsample. The program keeps that in one small file beside the config, `host.state.json`, or where `state_file` says. If it may not write there, as in the VM, the choice
lasts until the next start. A changed config wins over an older choice.

**DSD:** say `dsd = "native"` or `dsd = "dop"` for an output whose DAC takes it, and `max_dsd`. Native needs a target that can hand DSD to the DAC; DoP looks like PCM on the
way and needs a `max_rate_hz` of at least 192000 for DSD64, 384000 for DSD128, 768000 for DSD256. A DAC that does not know DoP plays it as faint noise. The player then lists the DSD
formats and modulators, or the config begins with one: `format = "dsd256"`.

**The longest filter**, `sinh-sinc-16m` with 16 million taps, works on music far ahead. Measured on an i9-12900K, both channels, music of 44.1 kHz:

| Up to | Memory | Music it needs ahead | From play to sound, track in RAM |
| --- | --- | --- | --- |
| 705.6 kHz | 0.12 GB | 15 s | 0.3 s |
| 176.4 kHz | 0.44 GB | 59 s | not measured |
| 88.2 kHz | 0.93 GB | 119 s | 2 s |

While a track is still loading, the sound waits until that much of it is there (or all of it). A seek at 88.2 kHz left a gap in the sound; at 705.6 kHz it did not.

**A target that preloads** (`preload = true`) plays a stream from its memory, without a connection. Protocol v1 has no message for it then: a stop, a pause, a seek, a new volume or filter does not reach it before
the stream is over, and the host refuses them or, for a stop, shows how long it plays on (`plays_on_s`). **So have a way to turn the sound down at the amplifier.** While it is still loading, a stop works at once. The
stream holds all queued tracks of one rate, so an album is one stream.

**Your own equaliser or room correction:** write a [tone setup](../../../../docs/dsp/tone-setups.md), name it under `[tone]` (`my-room = "room.tone"`) and put `my-room` into the output's
`processes`, before the limiter. It works behind the volume, at the output's rate. The host says at the start how much level it takes off, and ends with the reason if the file has a mistake. What a setup costs is not
measured: neither `--bench` nor the "too slow" check counts it.

**What a filter costs here:** `zeeflow-host --bench` prints it for every filter, dither, limiter and modulator at every rate, in less than a minute. On a processor with fast and slow
cores put `taskset -c 0` in front. The host measures the same by itself, once, while nothing plays: some three minutes with little load, given up at once for a play. The player then shows
figures from your computer in place of the author's, and with `dsp_cpus` set, a choice too slow for it is refused with the reason. `measure = false` turns it off.

Set `max_rate_hz` to what the DAC takes and `volume_max_db` to what your ears and speakers take: nothing the player sends gets past them.
`[threads]` with `realtime = true` needs the right `CAP_SYS_NICE`, `lock_memory = true` needs `CAP_IPC_LOCK` or a high `ulimit -l`; without them the program does not start.

| Exit code | |
| --- | --- |
| 0 | asked to stop (Ctrl-C, SIGTERM) |
| 2, 3 | no config file; something wrong in it |
| 4, 5 | the processors, the priority or the locked memory it was told to use are not to be had |
| 6, 7, 8 | the sender library; an output's DSP; the control port |

## Test

```sh
cargo test -p zeeflow-host       # config, processors, and every filter and dither at the rates it claims
ZF_SENDER_LIB_DIR=/var/tmp/zfsender cargo test -p zeeflow-host --test whole_host -- --ignored
```

The second needs python3 and the real sender. It serves FLAC files over HTTP, plays them through the program and compares what the receiver wrote: two tracks bit for bit
with DSP off, the same with preload, a tone through filter, volume, limiter and dither within 2.5 steps of 24 bits, DSD256 native and as DoP, and another filter chosen during a play, which goes on at the same place and is still
chosen after a restart.

## Ask your LLM

- "Read `host/engine/crates/zeeflow-host/README.md` and `host.example.toml`. My DAC takes (rate, bits), its target is at (address), my player at (address). Write my
  host.toml and explain each line."
- "The host says: (paste). Read `host/engine/crates/zeeflow-host/src` and tell me what is wrong and how to check it."
