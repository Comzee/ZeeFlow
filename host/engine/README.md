# The host program

Status: built by us, not measured

The program on the [host](../README.md): it fetches a track, computes, and sends finished samples to the target. Rust, one Cargo workspace.
From the internet it takes only small, well-known crates: FFT libraries for the DSP and `libc` ([credits](../../CREDITS.md)). It is made of small crates, so that you, or your LLM, can change one without
reading the rest.

```
 player ── HTTP/JSON ──>  control ──>  core  <── loader  <── HTTP ── the player's file listener
                                        │
                                   DSP parts (dsp-api, dsp-basic, dsp-*)
                                        │
                                      sender ── ZeeFlow ──> target
```

| Crate | Job |
| --- | --- |
| [`zeeflow-host`](crates/zeeflow-host) | the program: configuration, threads, processors |
| [`control`](crates/control/README.md) | the server for the [control API](../../player/control-api.md), and the `Engine` trait the core implements |
| [`core`](crates/core) | the player core: joins loader, DSP, ring and sender |
| [`loader`](crates/loader/README.md) | a whole track into RAM, FLAC decoding, the list, the preload of the next track |
| [`dsp-api`](crates/dsp-api) | the small types every filter, shaper and modulator is written against |
| [`dsp-basic`](crates/dsp-basic) | a plain set of DSP parts to start with |
| [`blind`](crates/blind), [`dsp-hearing`](crates/dsp-hearing) | the order, the limits and the figures of the [blind listening test](../../docs/dsp/listening-test.md); the hearing model behind it |
| other `dsp-*` | more filters, shapers and modulators: [the sound parts](../../docs/dsp/README.md), a page for each |
| [`sender`](crates/sender/README.md) | the Rust side of the [ZeeFlow sender](../sender/README.md), a C library |

## Build and test

You need [rustup](https://rustup.rs) and a C and C++ compiler. The first command downloads the compiler that `rust-toolchain.toml` names.

```sh
cd host/engine
cargo test                          # everything, on simulated devices; nothing plays
cargo test -p engine-loader         # one crate (the package name is in its Cargo.toml)
../sender/build.sh --out /var/tmp/zfsender                                       # the real sender library
ZF_SENDER_LIB_DIR=/var/tmp/zfsender cargo build --release -p zeeflow-host        # the program: target/release/zeeflow-host
```

Linux only: the loader's connect and the sender use Linux calls. On Windows or macOS build in a VM, in WSL or in a container. The program needs the real
sender library; the tests use its recording fake. [`crates/sender/README.md`](crates/sender/README.md) says how to point the build at it.

## Rules the crates share

- **No waiting on the audio path.** The sender's thread takes no lock, allocates nothing and writes no log. What may wait (network, decoding, clients) is on
  other threads and behind the ring.
- **No sample without a checked level.** A `Level` only comes from an output's limits, and an output only opens through `activate`
  ([`control/src/engine.rs`](crates/control/src/engine.rs)).
- **Every input has a limit**: sizes, times, the number of clients, the addresses that may be fetched.
- **Silent by default.** Logs are a Cargo feature (`debug-log`) for development; what goes wrong is in the status.

## Ask your LLM

- "Read `host/engine/README.md` and `crates/dsp-api`. Write a new crate `crates/dsp-mine` with one resampler, tests for its response, and add it to the host's
  configuration under a name."
- "Read `crates/control/src/engine.rs` and `crates/core`. Trace what happens from `PUT /v1/queue` to the first sample, naming the thread for each step."
