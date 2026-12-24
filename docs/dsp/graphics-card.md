# Long filters on a graphics card

`Status: built and measured by us` (digital measurements, on one NVIDIA RTX 2080 Ti). Code: [`host/engine/crates/dsp-card`](../../host/engine/crates/dsp-card/src/lib.rs). Derivations, more figures, dead ends: [graphics-card-notes.md](graphics-card-notes.md).

A long filter is a great many multiplications, all alike. A graphics card does many alike things at once. This part hands long filters and long convolutions (room, headphones) to an NVIDIA card. The processor stands by and takes over if the card fails, without a click.

**Same result.** Card and processor give the same numbers, to 296 dB below full scale. A 32-bit file ends at 192 dB.

**Start: `off`.** One core of an i9-12900K plays a million taps at 705.6 kHz in stereo at 32 times real time, and an open card draws 50 W more than a sleeping one. The card is for jobs that stay under about 5 times real time on the processor: one-stage filters straight to DSD rates, corrections of many channels at DSD rates. The program is built without it unless you ask.

## The choices

| Setting | What goes to the card | What you gain | What you pay |
| --- | --- | --- | --- |
| **`off`** (default) | nothing | nothing to install, no fan, 50 W less | extreme jobs need several cores, see below |
| `filters` | upsampling filters of a million taps and more | one-stage filters straight to DSD rates; the processor is free for a heavy modulator | 50 W while music plays; up to 0.75 s more delay at 44.1 kHz |
| `convolution` | corrections of a million taps and more | many channels at high rates | the same |
| `everything` | both | both | the same |

Shorter filters stay on the processor in any case (`FROM_TAPS`, a million): with 65,536 taps the processor alone runs at 73 times real time to 705.6 kHz in stereo, and with 4096 the card is the slower one.

A filter does not know where it runs. The card sits behind the [ordinary engine](resampling.md), so every filter design of ours can use it, unchanged.

## Speed, job by job

Times faster than real time, all channels together, best / typical of nine passes. The processor is **one** thread of the ordinary engine; both sides may collect 16,384 source samples. All copying is counted. The machine was busy with other work (load 9 to 17 on an i9-12900K), so both columns are lower than on a quiet one. `cargo run --release --features cuda --example worth -- 1048576 16 2 44100`

| Taps | Job | Channels | Processor, 1 thread | Card | Card : processor, typical |
| --- | --- | --- | --- | --- | --- |
| 4096 | same rate, 44.1 kHz | 2 | 1784 / 1522 | 233 / 227 | 0.15 |
| 65,536 | same rate, 44.1 kHz | 2 | 848 / 780 | 1419 / 1324 | 1.7 |
| 1 million | same rate, 44.1 kHz | 2 | 95 / 76 | 477 / 470 | 6.2 |
| 65,536 | 44.1 → 705.6 kHz | 2 | 88 / 73 | 233 / 213 | 2.9 |
| 1 million | 44.1 → 705.6 kHz | 2 | 41 / 32 | 493 / 363 | 11 |
| 1 million | 44.1 → 705.6 kHz | 8 | 8.8 / 8.2 | 129 / 111 | 14 |
| 262,144 | same rate, 192 kHz | 8 | 15 / 11 | 60 / 57 | 5.2 |
| 16 million | 44.1 → 705.6 kHz | 2 | 9.0 / 7.2 | 254 / 253 | 35 |
| 1 million | 44.1 kHz → DSD256 rate, **one stage** | 2 | 3.5 / 3.2 | 37 / 27 | 8.4 |
| 4 million | the same | 2 | 2.3 / 1.6 | 29 / 24 | 15 |
| 16 million | the same | 2 | 1.7 / 1.4 | 30 / 26 | 19 |
| 1 million | same rate, DSD64 rate, blocks of 262,144 | 8 | 1.5 / 1.1 | 7.0 / 6.2 | 5.6 |

How to read it:

- **What counts is the processor's column.** At 30 times real time a faster card changes nothing but the load. Under about 5 times a busy machine comes near its limit, and there the card adds reserve: one single stage to DSD rates with millions of taps, or corrections of many channels at DSD rates. With 8 channels at 512-fold and 16 million taps the processor would need more than four cores (measured with the stand-in: 0.2 times real time on one thread, card 3.6).
- **For DSD there is a second way.** [Two stages](resampling.md) differ from one by −225 dB at most and run at 36 to 40 times real time per channel on one thread.
- **On the card the length hardly matters**, the number of output samples does: at high ratios most of the time goes into copying.
- **Modulators stay on the processor.** Our [study](graphics-card-notes.md#a-1-bit-modulator-on-a-card): a simple one costs 4 to 9 ns per sample on the card and 11 to 17 on one thread, with 0 to 1.2 dB more noise.

### Power

Read from `nvidia-smi` with `worth --power`, 16 million taps to the DSD256 rate in stereo:

| | Card | Memory in use |
| --- | --- | --- |
| no program uses it | 8 W | 1 MB |
| open, nothing plays | 58 W | 548 MB |
| playing | 59 W | 548 MB |
| closed again | 8 W | 4 MB |

Computing adds 1 W, being awake 50. So the card is opened when the first long filter needs it and closed ten seconds after the last one is gone. (Freeing its memory is not enough: a program that keeps its connection to the card holds it at 25 W.) If a busy core takes 15 to 25 W, which we assume and did not measure, the card saves electricity only when it replaces three of them.

### Memory, start-up, delay

- **Card:** 16 bytes per tap, once for all channels, plus 160 MB for NVIDIA's own system. At equal rates each channel takes as much again. 26 MB for a million taps at 16-fold, 386 MB for 16 million at 256-fold.
- **Ordinary memory:** the same 16 bytes per tap for the stand-in, plus buffers: near 1 GB for 16 million taps at 256-fold.
- **Start-up:** 0.1 s for a million taps, 1.4 s for 16 million at 256-fold, plus a fraction of a second to wake the card.
- **Delay:** one block fills while the card works on the one before. With blocks of 16,384 samples that is up to 0.74 s at 44.1 kHz, on top of the filter's own. With files this is only a later start; a live source runs that much behind.

## When something goes wrong

The card has other users, a driver, and no memory protection. We tried what can happen, with a real card and with one made of software:

| Trouble | What you hear | What happens |
| --- | --- | --- |
| no card, no driver, built without `cuda`, card full | nothing | the ordinary engine does the work; the reason is told |
| the card is busy with other work | nothing | the processor computes the late blocks; after eight punctual results in a row the card is trusted again |
| the program's work on the card crashes, or the driver hangs | nothing | the processor goes on to the end; the card is not used again until the program restarts |
| the card returns something that is not a number, or louder than the filter can make it | nothing | the block is computed again, and this filter keeps to the processor |

**The last row protects your ears and speakers.** A wrong number *below* the loudest possible level is not noticed. None has turned up in our runs.

**One case can make a gap:** if the processor is too slow for the filter, it cannot take over in time. One block of 16 million taps at 256-fold (0.37 s of stereo music) takes it 0.22 to 0.27 s on one thread. `Opened::covered` answers this for any filter. If a single thread cannot play it, losing the card means a gap.

## How it works

1. The filter is dealt out into short *branches*, one per output sample between two input samples: 16 million taps at 256-fold are 256 branches of 65,536. The input is transformed once and used by all.
2. Each branch is a product of spectra, in blocks. The block length does not depend on the ratio, so one kind of transform serves every filter.
3. The kernels are our own, in 64-bit. A consumer card does 64-bit work at 1/32 of its normal speed, so they save 64-bit operations and nothing else.
4. **The audio thread never talks to the driver**, because a driver may block for any length of time. It puts a block into a slot and looks for the answer later; another thread does the talking.
5. **Why a takeover leaves no trace:** a block's output depends on the input only, never on earlier output, and the input is kept in ordinary memory. So either side can compute any block at any moment. There is nothing to cross-fade.

### Building it

```sh
cargo build --release -p dsp-card                                # nothing of NVIDIA's needed
CUDA_PATH=/usr/local/cuda cargo build --release -p dsp-card --features cuda   # needs nvcc
```

A program built with `cuda` also starts and plays on a computer without a card. In code:

```rust
let card = SharedCard::new(placement("filters").unwrap(), FROM_TAPS, Arc::new(|fir, where_| println!("{}: {where_}", fir.name)));
dsp_long_sinc::register(&mut registry, &card.convolver());       // any part that takes a convolver
```

A program that ends with `exit` calls `card.close()` first. Another maker's card needs the six functions of [`board.rs`](../../host/engine/crates/dsp-card/src/board.rs); nothing else knows about CUDA.

## Where every idea comes from

| Idea or constant | Source |
| --- | --- |
| Offering it at all, filters and convolution apart, falling back to the processor | [HQPlayer Desktop manual](https://signalyst.com/hqplayer-desktop/) 6.3.0, section 4.7: this part does the job of its publicly documented CUDA offload. Collected in [gpu-and-fpga.md](../research/dsp/10-numerics-realtime-implementation/gpu-and-fpga.md) |
| Branches (polyphase), overlap-save in equal parts | R. Crochiere, L. Rabiner, *Multirate Digital Signal Processing*, 1983; [partitioned-convolution-engineering.md](../research/dsp/10-numerics-realtime-implementation/partitioned-convolution-engineering.md) |
| One table of branches for any ratio up/down | worked out here: [notes](graphics-card-notes.md#one-table-of-short-branches) |
| Long transforms in two passes | D. Bailey, *FFTs in external or hierarchical memory*, 1990 |
| Butterfly of six fused operations, pairs in bit-reversed order without sorting | the first is common knowledge, the second worked out here: [notes](graphics-card-notes.md#why-nothing-has-to-be-sorted) |
| 32 KB on the chip per group, 1/32 speed in 64-bit | NVIDIA, [CUDA Programming Guide](https://docs.nvidia.com/cuda/cuda-programming-guide/); measured with [`probe.cu`](../../host/engine/crates/dsp-card/design/probe.cu) |
| Long sums in groups of 16 | [fft-and-convolution-error.md](../research/dsp/10-numerics-realtime-implementation/fft-and-convolution-error.md); the size measured here |
| No driver call on the audio thread | Yang and others, [ECRTS 2018](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.ECRTS.2018.20); Liu and others, [ECRTS 2024](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.ECRTS.2024.12) |
| Program starts without a driver | NVIDIA, [Best Practices Guide](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/index.html), static runtime |
| Letting the card sleep again | NVIDIA, [Runtime API](https://docs.nvidia.com/cuda/cuda-runtime-api/index.html), `cudaDeviceReset`; measured with [`worth.rs`](../../host/engine/crates/dsp-card/examples/worth.rs) |
| Takeover block by block, trust after 8, refusing impossible values, a million taps as the limit | worked out here: [notes](graphics-card-notes.md#the-audio-side) |

## Two versions, and why this one

We built the offload twice. **Large blocks** (this one) uses blocks of up to a million samples and a thread of its own for the card. **Small batches** used blocks of at most 2048 samples, up to 16 at a time, and waited for the card on the audio thread. Best passes on the same busy machine, stereo, nanoseconds per output sample:

| Taps, ratio | Large blocks | Small batches |
| --- | --- | --- |
| 4096, ×1 | 41 | **16** |
| 1 million, ×1 | **9.3** | 45 |
| 1 million, ×16 | **2.3** | 10 |
| 16 million, ×16 | **2.4** | 29 |
| 16 million, ×256 | **1.7** | 10 |

Small batches won only where the processor beats both. It had two real advantages, both in the notes: card and processor agreed bit for bit, and a filter too large for the card could be split between the two.

## Open

- Not measured yet: runs over hours, beside a game, on any other card, inside the player.
- The electricity at the wall. The figures are from the card's own meter.
- Whether a card without 64-bit units would do. Pairs of 32-bit numbers would be the way; not tried.
