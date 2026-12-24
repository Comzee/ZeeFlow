# Sizing the host: processor, memory, network

How big must the machine be? For stereo PCM, one modern desktop core carries a million-tap filter to 768 kHz with 3 to 6 % of its time. The heavy cases are elaborate DSD modulators and many channels. This page gives the formulas,
our measurements, and a small program to measure your own machine.

`Figures marked M were measured by us` on one core of a virtual machine on an Intel i9-12900K (desktop, 2021), 64-bit floating point. The
others are arithmetic. Single runs vary by 10 to 15 %.

## The short answer

| Job, stereo | One modern desktop core | Small ARM board | RAM for the host |
| --- | --- | --- | --- |
| Bit-perfect pass, no DSP | under 1 % | any | 1 GB (4 GB for long hi-res tracks) |
| Upsampling to 705.6/768k, short filters in stages | 1 to 3 % | yes | 4 GB |
| Upsampling to 705.6/768k, 1 million taps, by FFT | 3 to 6 % **M** | Pi 5 class: expected, measure it | 4 GB |
| Noise shaping at 705.6/768k | 1 to 2 % **M** | yes | nothing extra |
| Room correction, 65,536 taps at the source rate | under 1 % | yes | nothing extra |
| DSD256, plain 7th-order modulator | 14 to 25 % **M** | possible, one core per channel | 4 GB |
| DSD1024, plain | 60 to 100 % **M** (use two cores) | no | 4 to 8 GB: an equally steep filter has more taps at this rate |
| DSD256, look-ahead modulator, 4 to 8 paths | 270 to 580 % **M** | no | 4 GB |

A complete example: our host upsamples 96 kHz to 768 kHz with long filters, then does volume and noise shaping. Each of its two DSP threads
kept one **efficiency** core of the i9 7 % busy **M**.

Words used here: a **tap** is one coefficient of a filter; more taps make a steeper filter. A **multiply-add** is the basic step: one sample
times one tap, added to a sum. **FFT** is a fast way to do many of them at once.

## Work per second

`fs` is the output rate in Hz, `N` the number of taps, all per channel.

| Job | Multiply-adds or time per second | Example at 705.6 kHz |
| --- | --- | --- |
| Filter, computed directly in one stage, upsampling by `L` | `fs × N / L` | 4,126 taps, ×16: 0.18 billion |
| The same in two stages (×2, then ×8) | sum over stages of `rate out of the stage × taps / factor` | 517 + 185 taps: 0.04 billion |
| Long filter, directly | `fs × N / L` | 1 million taps, ×16: **46 billion**, several times what one core does |
| Long filter by FFT, block of `K` points, `K ≥ 2N` | about `fs × 5 × K × log2 K / (K − N)` elementary operations | 1 million taps, `K` = 2 million: 0.15 billion. **M: 30 ns per sample = 2 % of a core** |
| Noise shaper or DSD modulator | `rate × time per sample` | 10 ns at 705.6k: 0.7 % **M** |

What follows from this:

- **Above a few thousand taps, use the FFT.** It is hundreds of times cheaper than the direct way and also more accurate: the rounding error
  stays near −310 dB in 64-bit arithmetic **M**.
- **A steep filter belongs in the first, slow stage.** Splitting ×16 into ×2 and ×8 saves a factor of 4 to 5.
- **Correct the room before upsampling.** The same correction at 705.6 kHz needs 16 times the taps.
- **Use 64-bit floating point.** In 32 bits the FFT error sits near −136 dB **M**, close to the music's own floor.

### Large blocks or small ones

FFT work comes in blocks. Because the track is already in RAM, the host may take large ones:

| 1 million taps at 705.6 kHz | Block | Cost per output sample **M** | Times real time, one channel |
| --- | --- | --- | --- |
| one FFT block of 4 million points | 4.5 s | 27 ns | 53 |
| one FFT block of 2 million points | 1.5 s | 30 ns | 48 |
| cut into 16 parts | 93 ms | 35 ns | 41 |
| cut into 256 parts | 5.8 ms | 347 ns | 4 |

Small blocks matter only for live input, such as a microphone or a film. For music from files choose blocks around a second. A long filter also
delays the music by half its length (0.74 s for 1 million taps at 705.6 kHz), which the position display must subtract.

### Why modulators are different

A noise shaper corrects each sample with the error of the one before. So it cannot be spread over cores or vector units: only the speed of
**one** core counts. Give each channel its own core.

| Plain 7th-order DSD modulator **M** | Samples/s, stereo | Share of one core at 6.3 to 11 ns |
| --- | --- | --- |
| DSD64 | 5.6 million | 4 to 6 % |
| DSD128 | 11.3 million | 7 to 12 % |
| DSD256 | 22.6 million | 14 to 25 % |
| DSD512 | 45.2 million | 28 to 50 % |
| DSD1024 | 90.3 million | 57 to 99 % |

*Look-ahead* modulators try several futures for each bit and multiply this by 20 or more. The upsampling before the modulator comes on top.

## Memory

```
decoded track  = seconds × rate × channels × bytes per sample      (2 bytes for 16 bit, 4 for 24 bit)
host RAM       = 2 × largest decoded track + largest file + filters + about 300 MB
```

| Decoded, stereo | MB per minute | 10 minutes |
| --- | --- | --- |
| 44.1k / 16 bit | 10.6 | 106 MB |
| 96k / 24 | 46 | 461 MB |
| 192k / 24 | 92 | 922 MB |

- The factor 2 is the next track, loaded for a gapless change. The file is needed only while it is being decoded. Loading a 10-minute 192k/24
  track took 1.47 GB at its peak and 0.92 GB afterwards **M**.
- So **4 GB is right** for a host that plays everything up to 192 kHz. 1 GB is enough for CD quality.
- Set a limit in the program and refuse a track that does not fit. Otherwise the system kills the program in the middle of the music.
- **Filters**: with FFT blocks of twice the filter's length, about 16 bytes per tap for the filter and 32 for the working buffers.
  1 million taps: some 50 MB per channel.
- To hold the *finished* track instead, see the [preload tables](../docs/concepts/ram-preload.md#the-arithmetic): 369 MB per minute at 768 kHz.

## Cache and memory speed

The *cache* is fast memory inside the processor. As long as filter and buffers fit, the core runs at full speed; beyond that it waits for the
RAM. On our machine the same multiply-add loop did 8 to 10 billion per second in cache and 4.6 or fewer outside **M**.

- Short filters fit in any cache. A million-tap filter needs some 50 MB per channel and fits in few, yet still runs 40 times faster than
  real time because FFT passes read memory in order.
- Therefore a chip with a large cache or fast RAM gains more from long filters than one with many cores.
- Two channels share the RAM's speed: 23 GB/s with one thread, 33 with two, 41 with four **M**. More threads than channels rarely help.
- A VM reports an invented cache size. Do not let a program tune itself by it.

## Network

| Output, stereo, 32-bit words | Mbit/s | One 100 ms request | On the wire at 1 Gbit | At 100 Mbit |
| --- | --- | --- | --- | --- |
| 44.1 kHz | 2.8 | 35 kB | 0.3 ms | 3 ms |
| 192 kHz | 12.3 | 154 kB | 1.3 ms | 13 ms |
| 705.6 kHz | 45.2 | 564 kB | 4.8 ms | 48 ms |
| 768 kHz | 49.2 | 614 kB | 5.2 ms | 52 ms |

100 Mbit is enough for every row in normal play. It leaves little for a fast preload at the highest rates. Jumbo frames are not needed.

## Measure your own machine

[`bench.c`](bench.c) needs only a C compiler. It times the three costs above on one core:

```sh
cc -O3 -march=native -o bench bench.c -lm
taskset -c 2 ./bench          # processor 2; try a performance and an efficiency core
```

On our VM it printed 12.9 billion multiply-adds/s in cache, 1.3 from RAM, 10 ns per noise-shaper sample, and 7 % of the core for a million-tap
filter. Its FFT is a plain textbook one, about three times slower than the library behind the tables above. Take it as the careful estimate.

Then measure the real thing: render a track to a file or to nowhere, as fast as it goes.

```
speed = seconds of music / seconds of computing
```

| Speed of the complete DSP | What to expect |
| --- | --- |
| below 1 | impossible live; possible with [preload](../docs/concepts/ram-preload.md) and patience |
| 1 to 3 | will drop out when the machine gets warm or busy |
| 3 to 10 | room for a warm or busy machine |
| above 10 | the machine sleeps most of the time; choose a smaller or slower one if you like silence |

Measure after ten minutes of load, not at once: a small box slows down when it is hot. Compare the slowest block, not only the average.

## Processor choice in three lines

- **Speed per core counts before the number of cores**, because one channel runs on one core. Four cores cover stereo: one for the system, one per channel, one for the sender.
- **AVX2 and FMA** (Intel since 2013, AMD since 2015, some low-cost Intel chips later) double or quadruple filter speed. In a VM they are visible
  only with the processor type `host`.
- **A graphics card** can take over long filters and convolution but suits a plain modulator badly, because that is one long chain; it
  is not needed for anything in the first table. Measured: [long filters on a graphics card](../docs/dsp/graphics-card.md).

## Ask your LLM

- "Read host/sizing.md. Here is the output of bench.c on my machine (paste). My DAC takes 768 kHz PCM and DSD256. What can I run, with
  which margin?"
- "Read host/sizing.md. Here is my filter code. Which stage costs most, should it use an FFT, and how large should the blocks be?"
