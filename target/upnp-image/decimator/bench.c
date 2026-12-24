/* SPDX-License-Identifier: MIT */
/* Share of one core each rate needs, and the worst single block. */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include "decim.h"

static decimator dec;
static int32_t in[2 * DECIM_BLOCK], out[2 * (DECIM_BLOCK / 2 + 1)];

static double seconds(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + 1e-9 * (double)t.tv_nsec;
}

int main(void)
{
    volatile int32_t sink = 0;
    for (size_t i = 0; i < 2 * DECIM_BLOCK; i++)
        in[i] = (int32_t)(((uint32_t)rand() << 1 ^ (uint32_t)rand() >> 3) & 0x7fffff00u) - (1 << 30);
    for (size_t f = 0; f < N_FILTERS; f++) {
        const uint32_t rate = FILTERS[f].in_rate;
        decim_init(&dec, rate, 18, 0.0, 1);
        const size_t blocks = 20u * rate / DECIM_BLOCK;      /* 20 s of audio */
        double worst = 0, total = 0;
        for (size_t b = 0; b < blocks; b++) {
            const double t0 = seconds();
            decim_process(&dec, in, DECIM_BLOCK, out);
            const double t = seconds() - t0;
            total += t;
            if (t > worst) worst = t;
            sink ^= out[0];
        }
        const double audio = (double)blocks * DECIM_BLOCK / rate;
        printf("%6u Hz: %5.2f %% of one core, worst block %6.1f us of %6.1f us available\n",
               rate, 100 * total / audio, 1e6 * worst, 1e6 * DECIM_BLOCK / rate);
    }
    return (int)(sink & 0);
}
