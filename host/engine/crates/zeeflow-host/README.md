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
| `[output.<id>]`, one or more | the target's address, highest rate, word length, filter, dither, corrections, limiter, lowest, highest and first volume; what else its DAC needs, below |
| `[control]` | where the player reaches it. As soon as other machines can, a token is required |
| `[source]` | which addresses tracks may come from, and how much RAM they may take |
| `[threads]` | real-time priority, locked memory, processors. All off by default |
| `[host]` | name, the first output, the buffer, the state file, the [step to the DSD rate](../../../../docs/dsp/dsd-oversampling.md) |

Filter and dither in the config are the start. In the player you can choose others for each output from everything in `parts()` in [`lib.rs`](src/lib.rs), and how high to
upsample. The program keeps that in one small file beside the config, `host.state.json`, or where `state_file` says. If it may not write there, as in the VM, the choice
lasts until the next start. A changed config wins over an older choice.

**What a DAC needs:**

| Key | When |
| --- | --- |
| `rates_hz` | it lacks some rates up to `max_rate_hz` |
| `rate` | `own-family`, `as-needed`, `all-44k` or `all-48k`: [which rate goes out](../../../../docs/dsp/README.md#which-rate-goes-out). The player can change it |
| `dsd_48k = false` | it takes DSD at multiples of 44.1 kHz only |
| `pcm_trim_db` | it plays PCM louder than DSD: [figures](../../../../docs/sound-settings.md#pcm-louder-than-dsd) |
| `start_silence_ms` | it stays mute until it has found the rate, and swallows the first notes |
| `dop_input = true` | your library has DSD inside FLAC, below |
| `dsd_to_pcm`, `dsd_to_dsd` | with `dop_input`: another filter than `dsd-matched` for DSD that becomes [PCM](../../../../docs/dsp/from-dsd.md#the-choices), or than `dsd-dsd-matched` for DSD that becomes [new DSD](../../../../docs/dsp/dsd-to-dsd.md#which-noise-filter) |
| `changes = "in-buffer"` | level, pause, seek, stop and next shall be heard about 0.4 s sooner, and practically without a click: [changes in the buffer](../../../../docs/dsp/quiet-changes.md). It costs computing time at each change. Without the line it is `"behind-buffer"` |
| `soft_edges = true` | a track of a live album played by itself clicks less where it is cut: 80 ms through the silence beside it, and no sample of it changed. It misses some cuts, and takes a hard beat on the first sample for one: [the same page](../../../../docs/dsp/quiet-changes.md). Without the line it is `false` |
| `quick_pause = true` | the DSP shall rest in a pause. A DAC that goes mute at the fixed pattern of silence may click |

**DSD:** say `dsd = "native"` or `dsd = "dop"` for an output whose DAC takes it, and `max_dsd`. Native needs a target that can hand DSD to the DAC; DoP looks like PCM on the
way and needs a `max_rate_hz` of at least 192000 for DSD64, 384000 for DSD128, 768000 for DSD256. A DAC that does not know DoP plays it as faint noise. The player then lists the DSD
formats and modulators, or the config begins with one: `format = "dsd256"`.

**DSD inside FLAC:** some libraries keep DSD64 in 24-bit FLAC files of 176.4 or 192 kHz, with the marks of DoP in every frame. `dop_input = true` finds them by their first 32 frames; without it they are played as the PCM they look like, a faint noise.
Such a file must be untouched: a changed level or rate destroys the marks. DSF and DSDIFF files are not read.

| Format | What a DoP file becomes | What PCM becomes |
| --- | --- | --- |
| `pcm768` and the other PCM formats | PCM: 0 dB of DSD, 50 % modulation, becomes -6 dBFS. Then filter, volume and corrections as for any file | PCM |
| `dsd64` to `dsd1024` | DSD at that rate, made anew by the modulator, with volume and limiter | DSD |
| `follow`, with `dsd` set | DSD | PCM |

With `direct_dsd = true` and a DSD format or `follow`, the bits go out as they are, at their own rate. Nothing of the host reaches them then: no volume, fades, corrections or limiter. So the host asks for `volume_min_db = -3` and `volume_max_db = -3`,
which is the fixed level of PCM beside it, and **you need a volume control behind the DAC**: DSD comes at full level from the first moment. A pause or a seek cuts the bits and can click.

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
`processes`, before the limiter: it works behind the volume, at the output's rate. In `source_processes` it works ahead of the filter, at the file's rate, on 1/16 of the samples when 44.1 kHz becomes 705.6. The host says at the start how much level it takes off, and ends with the reason if the file has a mistake. What a setup costs is not
measured: neither `--bench` nor the "too slow" check counts it.

**A room correction from your own measurements:** `zeeflow-host --room-sweep sweep.wav` writes the test file, `zeeflow-host --room FOLDER low=45` makes `room.tone` and `room-report.txt` from the recordings in the folder, prints the report and says what to write into the config. Neither plays anything. A limiter has to follow the correction in `processes`: loud drums and bass reach up to 3 dB over full scale behind it. How, and all settings: [Room](../../../../docs/dsp/room.md).

**An R2R DAC whose step across zero you have measured:** write the figures under `[ladder]` (`measured = [18, 1.23, 1.16]`: bits, left, right) and take the dither [`ladder-measured`](../../../../docs/dsp/ladder-steady.md#a-dac-you-have-measured).

**What a filter costs here:** `zeeflow-host --bench` prints it for every filter, dither, limiter and modulator at every rate, in less than a minute. On a processor with fast and slow
cores put `taskset -c 0` in front. The host measures the same by itself, once, while nothing plays: some four minutes with little load, given up at once for a play. The player then shows
figures from your computer in place of the author's, and with `dsp_cpus` set, a choice too slow for it is refused with the reason. `measure = false` turns it off.

Set `max_rate_hz` to what the DAC takes and `volume_max_db` to what your ears and speakers take: nothing the player sends gets past them.
`[threads]` with `realtime = true` needs the right `CAP_SYS_NICE`, `lock_memory = true` needs `CAP_IPC_LOCK` or a high `ulimit -l`; without them the program does not start.

| Exit code | |
| --- | --- |
| 0 | asked to stop (Ctrl-C, SIGTERM) |
| 2, 3 | no config file; something wrong in it |
| 4, 5 | the processors, the priority or the locked memory it was told to use are not to be had |
| 6, 7, 8 | the sender library; an output's DSP; the control port |
| 9 | `--room`, `--room-sweep`: nothing was made, and why |

## Test

```sh
cargo test -p zeeflow-host       # config, processors, and every filter and dither at the rates it claims
ZF_SENDER_LIB_DIR=/var/tmp/zfsender cargo test -p zeeflow-host --test whole_host -- --ignored
```

The second needs python3 and the real sender. It serves FLAC files over HTTP, plays them through the program and compares what the receiver wrote: two tracks bit for bit
with DSP off, the same with preload, a tone through filter, volume, limiter and dither within 2.5 steps of 24 bits, DSD256 native and as DoP, DSD inside FLAC bit for bit, a tone setup behind the volume and ahead of the filter, [loudness](../../../../docs/dsp/loudness.md) chosen over the control API and heard at the target, and another filter chosen during a play, which goes on at the same place and is still
chosen after a restart.

## Ask your LLM

- "Read `host/engine/crates/zeeflow-host/README.md` and `host.example.toml`. My DAC takes (rate, bits), its target is at (address), my player at (address). Write my
  host.toml and explain each line."
- "The host says: (paste). Read `host/engine/crates/zeeflow-host/src` and tell me what is wrong and how to check it."
