# The host's binding of the ZeeFlow sender

The safe Rust side of [`zf_sender.h`](../../../sender/include/zf_sender.h), where the calls, threads, states and results are described. No dependency
beyond std; the crate is `engine-sender`.

`Status: built and measured by us`

```rust
let sender = Sender::new()?;                                                                // touches no network
let mut out = sender.open_output("zeeflow:192.168.1.50:18900", &OutputOptions::default(), my_source, my_listener)?;
out.set_format(Format::PcmS32, 705_600)?;
out.start()?;       // connect and play: pulls may begin before this returns, so the source is ready first
out.stop()?;        // also brings a Lost stream back to Configured; then set_format again if the rate or format changes
out.close()?;       // or drop
```

`Source::pull` returns the next block from RAM: whole frames, normally as many bytes as the hint says; when there is nothing, silence from `Format::fill_silence` (in DSD it is not zero); `Pull::End` to end
the stream. It runs on the stream thread and must not block, wait, allocate or make a control call.

For DSD, `Format::frame_rate` gives the rate for a DSD rate, and `Format::pack_dsd` turns the bytes of two modulators into frames. The library writes the DoP markers.

## What the wrapper makes impossible

- **A volume write.** The header has no call for one, the status is read-only, and a test looks at every name.
- A control call from a callback (`Error::Thread`), and two control calls at once (one lock per sender).
- An output that outlives its sender, and a callback after `close`.
- A panic crossing into C++: it is caught, counted in `Output::panics`, and the stream ends at its next pull.
- A library of another API version: `Sender::new` checks it first (`Error::AbiMismatch`).
- Heavy work on a callback thread: an `Output` dropped there costs three atomic operations; a cleanup thread closes it.
- The fake in a real program: `build.rs` refuses a release build without the real library.

## Which library is linked

| Build | Links |
| --- | --- |
| `ZF_SENDER_LIB_DIR=<dir with libzfsender.a>` | the real sender ([`host/sender/build.sh`](../../../sender/README.md)) |
| debug, without it | the recording fake (`host/sender/fake`), compiled by `build.rs`; `engine_sender::LINKED_FAKE` is true |
| release, without it | refused, unless `ZF_SENDER_ALLOW_FAKE=1` says that the fake is meant |

The program that hosts the sender is a glibc program, static with `-C target-feature=+crt-static` if you like. A musl target is refused: the C++ library is
built against glibc.

## Test

`cargo test -p engine-sender` in `host/engine` (needs `cc`, `c++`, `ar` and `nm`):

| Program | What |
| --- | --- |
| `tests/wrapper.rs` | every call against the fake on a manual clock: pacing, bytes, rates, refusals, losses, panics, late pulls |
| `tests/teardown.rs` | closes and drops inside each callback; a source that owns another output |
| `tests/alloc.rs` | no allocation, free or lock on the callback path, with planted faults |
| `tests/header.rs` | header, `src/ffi.rs` and library: the same functions and layouts, in C11 and C++17 |
| `tests/build_rules.rs` | what `build.rs` refuses |
| `tests/fake_required.rs` | fails when the real library is linked, because the tests that need the fake did not run |

## Ask your LLM

> Read `host/engine/crates/sender/README.md` and `src/sender.rs`. Write a small Rust program that plays a sine wave of 1 kHz at -60 dBFS to my target. Compute one
> second before the start and hand out slices of it: nothing may be allocated in `pull`.

> Read `host/sender/include/zf_sender.h` and this crate. I want the same binding for (Go, C#, Swift). Keep the rules under "What the wrapper makes impossible", and
> port `tests/wrapper.rs` first.
