# Graphics card: derivations, more figures, dead ends

Belongs to [graphics-card.md](graphics-card.md). Machine: RTX 2080 Ti (limit 200 W), PCIe 3.0 x16, i9-12900K, both shared with other work. "Best" is the best pass, "typical" the median.

## One table of short branches

With `h` at the rate source × up, output `m` of a conversion by up/down is `y[m] = Σ_i h[m·down − i·up] x[i]`. Write `m = up·j + p` and `i = down·(j − l) + q`, with `p` in 0..up and `q` in 0..down. The index of `h` becomes

    (up·j + p)·down − (down·(j − l) + q)·up  =  up·down·l + p·down − q·up,

and `j` is gone. So each pair (p, q) has one short filter in `l`, and output branch `p` is the sum of `down` ordinary convolutions of the input branches `q`. The smallest `p·down − q·up` is above `−up·down`, so `l` starts at 0. A test checks that every tap is used exactly once.

- The transform length does not depend on the ratio: a power of two also for 160/147 or 7. One transform serves the whole crate.
- A high ratio becomes many equal small jobs, which is what a card is good at.
- An upsampler and a room correction are the same program; the second has one branch.

The usual alternative, one long transform at the output rate, needs 2^25 points for 16 million taps and a new length for every odd ratio. The price of branches: a ratio such as 2560/147 needs `up·down·block·16` bytes however short the filter is. Do that in two stages, 160/147 and 16.

## The kernels

A consumer card does 64-bit arithmetic at 1/32 of its 32-bit speed. [`probe.cu`](../../host/engine/crates/dsp-card/design/probe.cu) measures 154 billion operations a second, 12.4 GB/s to the card, 13.1 back, 4.8 µs for a launch with waiting. Everything but the 64-bit work is nearly free, so only that is saved.

**Butterfly.** `a + w·b` takes four fused multiply-adds, `a − w·b` as `2a − (a + w·b)` two more: six in place of ten. A transform of N points costs `3·N·log2 N`, with no multiplication between the two passes, since each layer reads its factor from the full table. Radix 8 or 16 in plain arithmetic needs 3.3 to 3.5 `N·log2 N`.

**Count per output** (block 2^14, 4 partitions): products 16, joining real spectra 5, ten row layers 28, four column layers 12: 61 operations, 0.40 ns. Measured with [`kernels.cu`](../../host/engine/crates/dsp-card/design/kernels.cu): 0.37 at 256-fold, 0.57 at 16-fold, where the forward transforms weigh more. With 8 partitions and more the card's memory begins to limit.

**Sizes.** A group of threads may use 48 KB on the chip. 2048 complex points take 32. So blocks up to 2^11 need one pass, up to 2^20 two. A cycle holds at most 2^22 outputs, 32 MB per buffer.

**On the processor** the output branches are put together eight at a time, one cache line: twice the speed at 256-fold.

**Estimate.** `Layout::cost` counts `3·log2(block) + 8` per transform and 4 per product and takes the cheapest block inside the permitted delay. A rough guide, not a tuned planner.

## Why nothing has to be sorted

Let `r` be the place of bin `k` in bit-reversed order, N = 2^b.

*Partner.* Real signals need bins `k` and `N − k` together. For `k ≠ 0` write `k = …c 1 0…0` with its lowest 1. In two's complement `N − k` keeps that 1 and the zeros below and inverts all bits above. Reversal turns "above the lowest 1" into "below the highest 1". So the partner of `r` is `r` with all bits below its highest 1 inverted. Partners lie in the same group `[2^m, 2^(m+1))` and run through it from both ends; `r = 0` (`k = 0`) and `r = 1` (`k = N/2`) are their own. `r = u + 2^(m−1)` for `u` in `[2^(m−1), 2^m)` lists each pair once. The upper bits of `r` obey the same rule, so whole rows of 1024 bins are partners of whole rows, and one group of threads can hold both.

*Factors of the forward transform.* A node splits `x^(2m) − e^(−2πiθ)` into `x^m ∓ e^(−πiθ)`. Its children have `θ/2` and `θ/2 + 1/2`. From `θ = 0` on, node `g` of any layer has `θ` = the bits of `g`, lowest worth 1/2, next 1/4 and so on. It does not depend on the layer: one table of N/2 values serves all. Leaf `r` stands for `x = e^(−2πi·rev(r)/N)`, so the output comes in the order in which the inverse transform wants its input.

*Halves.* The two real-to-complex steps each carry a factor ½. The kernels leave both out; the card's filter spectra are divided by 4N instead of 2N. Powers of two: nothing is rounded.

## The audio side

**Delay.** One cycle fills while the card works on the one before: at most two cycles less one sample are held back, one without a card. `Channel::lag` states it.

**What is late.** With a known rate a result is due one cycle after it was handed over; the audio side waits up to half a cycle more, then computes the cycle itself. With an unknown rate (behind the ordinary engine nobody states it) it waits until 250 ms after handing over. While music plays, a cycle of 372 ms is longer than that, so there it never waits at all; it waits only while a buffer is filled, when calls come faster than the music. After a late result it does not wait again until 8 in a row were punctual, so a card that is always slow costs one wait. If all 4 slots are full, a cycle is left out, and the card is not used until it has seen as many cycles as the filter remembers.

**The worker** looks at the slots by itself (every 20 µs during work, 1 ms otherwise, 10 ms with no filter loaded), so nobody has to wake it and the audio thread makes no system call unless it waits.

**The time of a takeover** (`Opened::rescue`) is measured in the middle of made-up music with every old block transformed anew. Measured on the first blocks after silence it came out eight times too short for 16 million taps at 16-fold (4 ms instead of 32), because blocks of silence are skipped.

**Closing.** The hardware stays awake as long as the process keeps its connection: 58 W open, 25 W with everything freed but the connection kept, 8 W after `cudaDeviceReset`. The reset hits every user of the card in the process, so `card.cu` counts them, and the last one does it. A program must not end while its driver is cleaning up: 1 of 80 short programs crashed that way, 0 of 320 since the last handle waits.

## Bad input and bad results

One value that is not a number would spoil as many blocks as the filter has. Such values become silence at the door. Values above 2^20 (+120 dB) are cut to that: rounding errors are relative to the loudest sample in the block, and at 2^20 they stay below −180 dBFS for its neighbours.

A result is refused if a value is no number, or above *largest input so far × largest sum of |tap| over one branch*. No correct output can be. Two stages multiply their sums. Testing costs one pass over the output. Consumer cards have no error correction in their memory; a flipped bit in a small digit passes unnoticed and is as quiet as it is small.

## Accuracy

Against sums with about 106 bits (`tests/exact.rs`), white noise at full scale, dBFS:

| Filter | Block, partitions | Processor rms / largest | Card rms / largest |
| --- | --- | --- | --- |
| 4000, ×1 | 2^11, 2 | −312.1 / −299.1 | −313.1 / −301.2 |
| 65,536, ×1 | 2^8, 256 | −313.9 / −301.2 | −314.6 / −301.0 |
| 100,001, ×160/147 | 2^7, 1 | −314.2 / −301.4 | −314.8 / −302.4 |
| 1M, ×16 | 2^14, 4 | −310.9 / −296.7 | −312.3 / −299.5 |
| 16M, ×256 | 2^14, 4 | −310.7 / −299.6 | −313.0 / −301.9 |

Against the ordinary engine, largest single difference: −296 to −301 dB in 14 cases of `worth.rs`. With 1024 partitions one running sum gives −305 rms, groups of 16 give −312. The result does not depend on how the music is cut into calls, bit for bit. Card and processor differ in the last bits, so music in which both took part is not reproducible to the last bit.

## Block length

1M taps, ×16, stereo, typical, times real time:

| Block | 2^8 | 2^10 | 2^11 | 2^12 | 2^13 | 2^14 | 2^15 | 2^16 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Cycle, 44.1 kHz | 6 ms | 23 | 46 | 93 | 186 | 372 | 743 | 1486 |
| Card | 7.7 | 54 | 91 | 195 | 262 | 355 | 274 | 261 |
| Stand-in, 1 thread | 1.6 | 3.5 | 8.7 | 13 | 16 | 40 | 27 | 33 |

Several short blocks per cycle do as well as one long one (64k taps ×1, 32 blocks of 1024: 1358; one of 1024: 49). The card needs large portions, however they are made. A job costs it about 0.2 ms at least.

`SharedCard` takes 2^14, so that a takeover fits a player's buffer of 0.4 s. `Offload` alone takes 2^15, which was 1.7 to 2.7 times faster for some long filters. For corrections at DSD rates 2^14 samples are only 6 ms, too short for the card: `Offload::open` with the true rate and `longest_cycle` 2^18 ran a million taps for 8 channels at 2.8 MHz at 6.2 times real time instead of 1.8, the stand-in at 1.1.

**The stand-in against the ordinary engine.** At high ratios in one stage it was up to twice as fast as the ordinary one with the same block (1M taps ×256: 6.5 against 3.2 times real time, stereo, one thread), because its transforms are short and stay in the cache. Two stages beat both by far.

## Where the time goes

For 256-fold in stereo a cycle takes 11.6 ms, of which the kernels are about 4; the rest is the bus and copying in ordinary memory.

| Measure | Before | After |
| --- | --- | --- |
| two layers of a transform between two waits (4 partitions) | 0.525 ns per output | 0.487 |
| short transforms spread over the whole card, 160/147, block 2^7 | 0.90 ms per cycle | 0.29 |
| ×16, block 2^8, 256 partitions | 1.66 ms | 0.36 |

Work memory of 8, 16, 64, 256 MB: 2.54, 2.40, 2.21, 1.94 ms in one run, 2.18, 2.05, 1.85, 2.21 in another. 64 MB is used: 256 was faster in one run and slower in the other.

## Trouble

Tried with the real card: 200 ms of foreign work with cycles of 10 ms (4 late, about 25 cycles by the processor, card back by itself, largest difference −301 dB); a real crash (CUDA error 719, rest by the processor, −302 dB). With a card made of software: death, a driver that hangs for 3 s, 25 slow cycles, full memory, spoilt results. `examples/player.rs` rehearses it at real speed: `player 1048576 256 2 44100 10 --busy 1500`.

## A 1-bit modulator on a card

*The problem.* A modulator decides bit by bit, and every decision needs the one before. Cut the music and start each piece from zero, and the noise in the audible band rises from −211 to −67 dB.

*Known* ([parallel-modulators.md](../research/dsp/10-numerics-realtime-implementation/parallel-modulators.md)): in a chain of integrators with whole-number states and decisions of ±1, the states modulo 2 follow from the input alone. A piece started in the right class differs from the true loop by even whole numbers, and one can wait until the important ones are zero.

*What a join costs.* With states `x_1 … x_m` and a leftover difference `d_i` at the join, going through the chain from its end gives

    e = (z − 1)^m·x_m + Σ d_i·(z − 1)^(i−1)·δ      (δ: one pulse at the join),

and at the audio frequency ω in radians per sample `|z − 1| ≈ ω`. So a difference in state `i` is heard with the weight `ω^(i−1)`. At DSD256 and 20 kHz ω is 1/90: `d_1` must be zero, `d_7` may be anything.

*Bridges* (new here). From the true end of each piece 256 copies of the loop run on, each disturbed a little in its first 48 decisions. Each is a legal output. The join is made where one of them meets the next piece best. [`study.py`](../../host/engine/crates/dsp-card/design/modulator/study.py), noise 20 Hz to 20 kHz, DSD256, a join every 2.9 ms:

| 7th order | Noise |
| --- | --- |
| not cut | −210.6 dB |
| cut, start from zero | −66.7 |
| 1, 32, 256, 1024 bridges | −176.6, −199.7, −208.7, −209.6 |

Quiet tones, silence, two high tones and pink noise lose 0 to 1.2 dB; DSD64 and DSD128 nothing; DSD1024 falls from −301 to −270. For silence the highest line stands 31 dB over the mean in place of 24.

*Speed:* 4 to 9 ns per sample on the card, 11 to 17 on one busy thread.

*Why it is not in the crate:* with a simple loop one core already does stereo DSD1024. All zeros of the noise curve must lie at 0 Hz, which costs tens of dB at DSD64. Behaviour near overload was not examined. A heavy modulator that follows many candidates per bit could gain more; not tried. A US patent (7,868,801) touches modulators computed in parallel pieces; we have not checked what it covers. So it stays a study.

A simpler version, second order with the residues as starting values and every join verified, was correct only where the check passed, and faster by little. Dropped.

## Small blocks on the card

Blocks of 2 to 2048 samples, 1 to 16 at a time, were tried and left out. A million taps took 45 ns per output sample at ratio 1 and 10 at 16-fold, against 9.3 and 2.3 with large blocks, and the audio thread had to wait for the card. Two ideas from it:

- *Bit for bit the same.* With fused operations switched off on the card, the same tables and sums in the same groups on both sides, card and processor give identical files. Cost: more operations per butterfly. Useful for proving things; without it the two differ at −296 dB.
- *Split filters.* The first partitions on the card, the rest on the processor; or old input kept as samples and transformed again when needed, which brought 16 million taps at equal rates for 8 channels into 606 MB instead of over 2 GB, at 97 kHz per channel. Only of use on a small card.

## Considered and left out

- Pairs of 32-bit numbers (about 48 bits, −280 dB): perhaps 1.5 to 3 times as fast in the kernels, but the bus is the limit already. The way for cards without 64-bit units.
- An exact transform over whole numbers: card and processor would agree to the bit without care.
- Blocks of unequal length: they save delay, not work.
- Another maker's card: the four kernels use only 256 threads per group, 32 KB of group memory, waits, 64-bit numbers, bit reversal and leading zeros. Not tried.
