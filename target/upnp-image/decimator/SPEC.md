# Decimation filter specification

Made for a DAC that takes 32, 44.1 and 48 kHz only, on a Raspberry Pi CM4 (Cortex-A72, 64-bit OS).

## 1. Filters

Symmetric FIR, odd length, direct decimation in a single stage. Exactly linear phase.

| | 96 to 48 | 192 to 48 | 88.2 to 44.1 | 176.4 to 44.1 |
|---|---|---|---|---|
| Decimation M | 2 | 4 | 2 | 4 |
| Taps N | 145 | 305 | 193 | 417 |
| Taps per side S | 72 | 152 | 96 | 208 |
| Kaiser beta | 11.55 | 11.50 | 11.45 | 11.60 |
| Cutoff fc, -6 dB (Hz) | 25970 | 25896 | 23403 | 23312 |
| Target passband / stopband (% of output Nyquist) | 98.5 / 120 | 98.5 / 120 | 99 / 115 | 99 / 115 |
| Achieved, about the same centre | 98.5 / 117.9 | 98.3 / 117.5 | 99.0 / 113.3 | 98.8 / 112.6 |
| Gain at passband edge | -0.0003 dB | -0.0001 dB | -0.0005 dB | -0.0004 dB |
| Gain at output Nyquist | -0.010 dB | -0.008 dB | -0.010 dB | -0.010 dB |
| Gain at target stopband edge | -115 dB | -117 dB | -115 dB | -117 dB |
| Worst alias landing below 16 kHz | -120 dB | -120 dB | -120 dB | -123 dB |
| Worst alias landing below 18 kHz | -118 dB | -118 dB | -117 dB | -119 dB |
| Aliases above -60 dB reach down to | 20.0 kHz | 20.2 kHz | 19.3 kHz | 19.5 kHz |
| Ringing above -100 dB of peak, each side | 0.69 ms | 0.73 ms | 1.00 ms | 1.07 ms |
| Filter delay | 0.75 ms | 0.79 ms | 1.09 ms | 1.18 ms |

All edges are inside the allowed +/-0.2 % (passband) and +/-2.5 % (stopband). The tolerance was used to make S a multiple of 8, so the vector loop has no remainder.

### Definition

With n = -S..S and fs the input rate:

    y(n) = n / (S + 0.5)
    w(n) = I0(beta * sqrt(1 - y(n)^2)) / I0(beta)        modified Kaiser (SoX form)
    h(n) = sinc(2 * fc / fs * n) * w(n),  sinc(x) = sin(pi x) / (pi x)
    h    = h / sum(h)
    c(n) = round(h(n) * 2^31), then c(0) is adjusted so that sum(c) = 2^31 exactly

The integers in `coeffs.h` are the reference; the formula documents where they came from.

## 2. Arithmetic

| Quantity | Format |
|---|---|
| Input sample | 24-bit signed (top bits of S32_LE) |
| Mirrored pair sum | 25-bit in int32 |
| Coefficient | Q31, int32 |
| Accumulator | Q54, int64; at most 56 of 64 bits used, so it cannot overflow |
| Rounding | once, at the output |
| Dither | TPDF, +/-1 output step, xoroshiro128+ |
| Output | 16, 18, 20 or 24 bits, left-justified in S32_LE (default 18) |

Everything before the output step is exact: no intermediate rounding, no overflow, no denormals.

### Coefficient word length

Worst alias landing below 18 kHz after plain rounding:

| Coefficient bits | 96 | 192 | 88.2 | 176.4 |
|---|---|---|---|---|
| 16 | -67 | -66 | -67 | -61 dB |
| 20 | -96 | -89 | -90 | -89 dB |
| 24 | -118 | -107 | -115 | -112 dB |
| 32 (used) | -118 | -118 | -117 | -119 dB |

32-bit coefficients change the response by less than -157 dB, so rounding places no limit on the band edges.

### Integer or floating point

Estimated Cortex-A72 cycles per 4 taps each side, stereo (llvm-mca 18, data in L1):

| Kernel | Cycles | Accumulation error |
|---|---|---|
| int32 x int32 to int64 (used) | 8 | none |
| float32 | 10 | about -140 dBFS |
| float64 | 14 | negligible |

## 3. Load

Estimated from the figures above at 1.5 GHz, allowing 40 cycles per output frame for dither and overhead:

| Input rate | Share of one core |
|---|---|
| 96 kHz | 0.6 % |
| 192 kHz | 1.1 % |
| 88.2 kHz | 0.7 % |
| 176.4 kHz | 1.4 % |

These exclude system calls and are estimates. Measured on a CM4 with `bench.c`: 0.69, 1.40, 0.81 and 1.70 %.

Filter state is 8.3 kB and the filter code about 4 kB, so both fit in the level 1 caches (32 kB data, 48 kB instruction).

## 4. Build and run

    ./test.sh        the test below, on any PC
    cc -O3 -mcpu=cortex-a72 -flto -o bench bench.c decim.c -lm && ./bench        on the Pi: the real load

The library (`decim.c`, `decim.h`, `coeffs.h`) has no I/O and can be linked into a player directly; MPD's output in `../mpd-zfrelease/` does that. A change of input rate needs a new `decim_init`. If `clipped` counts up, give `decim_init` an attenuation.

## 5. Verification done

- Output is bit-identical to an exact big-integer reference in Python for all 4 rates and all 4 word lengths, including full-scale worst-case input and random call sizes. Checked for the ARM NEON build and the ARM scalar build (both under QEMU emulation), and a native x86 build with address and undefined-behaviour checks.
- End-to-end tone tests of the ARM program: aliases as specified; total error with a 997 Hz tone -108.4 dBFS, equal to the theoretical 18-bit TPDF noise.

- `test.sh`: 4 rates, 4 word lengths, 200 calls of random size each with full-scale random input. The NEON build on a CM4 and a scalar x86 build with address and undefined-behaviour checks gave the 16 hashes in `hash.expected`.
