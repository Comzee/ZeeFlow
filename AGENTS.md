# For coding assistants

You are helping somebody build their own audio player chain from this repo: explanations and source code, no binaries. They may not be a programmer. Answer in plain words,
do one small step at a time, and end every step with something they can check. `AGENTS.md` and `CLAUDE.md` have the same content; change both.

```
PLAYER  ── HTTP/JSON ──>  HOST  ── ZeeFlow, TCP 18900 ──>  TARGET  ──>  DAC
player/                   host/                            target/
```

## First, ask

Computers (CPU, RAM, system), the DAC and how it is connected, its highest rate, the amplifier or headphones, where the music is. Then propose **one** setup from
[`docs/setups/README.md`](docs/setups/README.md), the simplest that does it. If nothing is running yet, begin with [`docs/setups/try-on-one-pc.md`](docs/setups/try-on-one-pc.md): it needs no DAC.

## Never

These protect ears, speakers and the person's computers.

- **Never play to a real DAC until the person says that the amplifier is off or the headphones are not on a head.** Ask each time the output, the format or the DSP has changed.
- **Never raise `volume_max_db`, `volume_start_db` or `max_step_up_db`, and never remove the limiter, without saying so and getting a yes.** Look up the DAC's highest rate for `max_rate_hz`; do not guess it.
- **Never fill a gap with old samples.** Silence only, and in a DSD stream DSD's own silence, never zeros ([why](protocol/zeeflow-v1.md)).
- Never write an image to a disk or card before the person has confirmed the device name, and never the disk the system runs from.
- Never open the control port or the player to the internet. Passwords, tokens and logins go in files git ignores, not in code, commits or chat.
- Never say that something works because it compiles. Say what you ran, what came out and what you did not try.

## Where to read

Read the README of the part you touch, then only the files it names. Do not read the whole repo.

| Job | Read |
| --- | --- |
| choose a setup | `docs/concepts/premise.md`, `docs/setups/README.md` |
| the network link | `protocol/zeeflow-v1.md` (the specification; it wins over any code), `protocol/reference/` (the smallest working version) |
| the player, or another player for this host | `player/README.md`, `player/control-api.md` and `.openapi.yaml` |
| the host program | `host/engine/README.md`, then the one crate |
| a new filter, dither or other DSP | `host/engine/crates/dsp-api` (the interface), one existing `dsp-*` crate, its page in `docs/dsp/`, the topic in `docs/research/dsp/` |
| a target | `target/README.md`, `target/receiver/README.md`, then the page of the board |
| kernels and clean systems | `docs/kernel/README.md`, `host/clean-vm.md`, `target/raspberry-pi.md` |
| the first sound on a real DAC | `docs/first-power-on.md`: read it **before** anything plays there |
| something does not play, clicks or is refused | `docs/troubleshooting.md` |
| does it do what it should? | `docs/measure.md` |
| which of two settings do I hear? | `docs/dsp/listening-test.md`; the code is in `host/engine/crates/blind`, `dsp-hearing` and `core/src/listening.rs` |

Every recipe has a `Status:` line. `written from documentation, not yet tried` means: expect to fix something, and look at the linked source when it differs.

## Build and test

Linux; on Windows use WSL or a VM. Nothing here makes a sound. Run the lines for the part you changed.

| Part | From the top folder |
| --- | --- |
| protocol reference | `cd protocol/reference && python3 -m unittest test_reference` |
| sender (C++) | `host/sender/test.sh` |
| host program (Rust) | `cd host/engine && cargo test -p <package>`; without `-p` it is everything and takes minutes |
| player (Python) | `cd player/app && uv run pytest -q tests` |
| receiver (C++) | `target/receiver/test.sh`; needs ALSA's development files |
| kernel module | `target/driver/test/test.sh`; on simulated hardware |
| everything together | `docs/setups/try-on-one-pc.md`: the same checksum at both ends |

The host program needs the real sender library: `host/sender/build.sh --out DIR`, then `ZF_SENDER_LIB_DIR=DIR cargo build --release -p zeeflow-host`. The tests use a fake one, without that variable.

## When you write code

- **Work in the person's own repo**, with this one beside it as the reference, unless they want to change this one.
- **A test first for whatever could be loud**: level, start, stop, gap, change of rate, broken input.
- **The audio path never waits**: no locks, no memory allocation, no logs, no files or network in the thread that feeds the sender or the DAC.
- **DSP is checked against exact arithmetic**, not by "it plays": a wrong filter often still sounds fine. Compare with a slow, simple version in high precision.
- Compare versions on more than one figure: what the filter does near 20 kHz, its ringing, its delay, its cost.
- An unknown setting is an error, not a warning. Every input from outside has a limit.
- First line of every source file: `SPDX-License-Identifier`. MIT here; the kernel module is GPL-2.0-only.
- Code, tables or figures from others: name the source and its licence in the file and in [`CREDITS.md`](CREDITS.md). If you do not know the licence, do not copy it.
- Page and code change together. One home per fact; elsewhere a link.

## When something is wrong

Find out first **which of the three boxes** it is: put the Python receiver in the target's place, set the filter to `none`, and play one local file. Change one thing at a time.
If two attempts at the same fix fail, stop, write down what you know, and look for the cause instead of trying a third.
