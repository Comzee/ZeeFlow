/* SPDX-License-Identifier: MIT */
/* Linear-phase integer decimator: 96/192 -> 48 kHz, 88.2/176.4 -> 44.1 kHz.
 *
 * Stereo, interleaved int32 in and out, 24-bit audio in the top bits (S32_LE;
 * the low 8 input bits are ignored). No allocation, no floating point in the
 * audio path, and results are bit-identical with and without NEON.
 */
#ifndef DECIM_H
#define DECIM_H
#include <stddef.h>
#include <stdint.h>
#include "coeffs.h"

#define DECIM_BLOCK 512u   /* most input frames handled per inner pass */

typedef struct {
    /* L,R frames right-justified to 24 bits: history, then new input */
    _Alignas(64) int32_t buf[2 * (MAX_TAPS - 1 + DECIM_BLOCK)];
    _Alignas(64) int32_t taps[MAX_SIDE];
    int32_t centre;
    uint32_t side, hist, decim;
    uint32_t skip;          /* input frames until the next output is due */
    uint32_t shift;         /* from accumulator to the output word */
    uint32_t bits;
    uint64_t rng[2];
    uint64_t clipped;       /* output samples that hit full scale */
} decimator;

/* bits: 16, 18, 20 or 24. atten_db: 0 or more, applied to the coefficients.
 * Returns 0, or -1 if the rate or an argument is not supported. */
int decim_init(decimator *d, uint32_t in_rate, unsigned bits, double atten_db,
               uint64_t seed);

/* Any number of frames, including odd ones; state carries over between calls.
 * out needs room for frames / decim + 1 frames. Returns frames written. */
size_t decim_process(decimator *d, const int32_t *in, size_t frames, int32_t *out);

#endif
