/* SPDX-License-Identifier: MIT */
#include "decim.h"
#include <math.h>
#include <string.h>

#if defined(__ARM_NEON) && defined(__aarch64__) && !defined(DECIM_NO_NEON)
#include <arm_neon.h>
#define USE_NEON 1
#endif

/* Fixed point: samples are 24-bit (Q23), taps are Q31, products are summed in
 * int64 as Q54. Sum |tap| is below 2.4, so the sum needs at most 56 bits of 63:
 * it cannot overflow and nothing is rounded before the final step. */
#define ACC_FRAC 54

/* xoroshiro128+ (Blackman and Vigna, public domain) */
static inline uint64_t next_random(uint64_t s[2])
{
    const uint64_t a = s[0], r = a + s[1];
    const uint64_t b = s[1] ^ a;
    s[0] = ((a << 24) | (a >> 40)) ^ b ^ (b << 16);
    s[1] = (b << 37) | (b >> 27);
    return r;
}

/* One stereo output. mid points at the L sample of the centre frame.
 * Symmetric taps: add the two mirrored frames, then multiply once. */
static inline void fir_stereo(const int32_t *mid, const int32_t *taps,
                              uint32_t side, int32_t centre, int64_t acc[2])
{
#ifdef USE_NEON
    int64x2_t a0 = vmull_n_s32(vld1_s32(mid), centre);
    int64x2_t a1 = vdupq_n_s64(0);
    const int32_t *fwd = mid + 2, *rev = mid - 4;
    for (uint32_t k = 0; k < side; k += 4, fwd += 8, rev -= 8) {
        const int32x4_t c = vld1q_s32(taps + k);
        const int32x4_t r0 = vld1q_s32(rev), r1 = vld1q_s32(rev - 4);
        /* swap the two frames of each reversed vector */
        const int32x4_t s0 = vaddq_s32(vld1q_s32(fwd), vextq_s32(r0, r0, 2));
        const int32x4_t s1 = vaddq_s32(vld1q_s32(fwd + 4), vextq_s32(r1, r1, 2));
        a0 = vmlal_laneq_s32(a0, vget_low_s32(s0), c, 0);
        a1 = vmlal_high_laneq_s32(a1, s0, c, 1);
        a0 = vmlal_laneq_s32(a0, vget_low_s32(s1), c, 2);
        a1 = vmlal_high_laneq_s32(a1, s1, c, 3);
    }
    vst1q_s64(acc, vaddq_s64(a0, a1));
#else
    int64_t l = (int64_t)mid[0] * centre, r = (int64_t)mid[1] * centre;
    for (uint32_t k = 0; k < side; k++) {
        const ptrdiff_t j = 2 * ((ptrdiff_t)k + 1);
        l += (int64_t)(mid[j] + mid[-j]) * taps[k];
        r += (int64_t)(mid[j + 1] + mid[-j + 1]) * taps[k];
    }
    acc[0] = l;
    acc[1] = r;
#endif
}

/* TPDF dither (+/- 1 output step), round, clip, left-justify in 32 bits. */
static inline int32_t quantise(decimator *d, int64_t acc)
{
    const uint64_t r = next_random(d->rng);
    const int64_t half = INT64_C(1) << (d->shift - 1);
    const int64_t u1 = (int64_t)(r >> 32), u2 = (int64_t)(r & 0xffffffffu);
    const int64_t step = INT64_C(1) << d->shift;
    /* 32 random bits scaled to one step */
    const int64_t dither = d->shift >= 32 ? (u1 - u2) * (step >> 32)
                                          : (u1 - u2) / (INT64_C(1) << (32 - d->shift));
    int64_t y = (acc + half + dither) >> d->shift;
    const int64_t max = (INT64_C(1) << (d->bits - 1)) - 1;
    if (y > max) { y = max; d->clipped++; }
    else if (y < -max - 1) { y = -max - 1; d->clipped++; }
    return (int32_t)(y * (INT64_C(1) << (32 - d->bits)));
}

int decim_init(decimator *d, uint32_t in_rate, unsigned bits, double atten_db,
               uint64_t seed)
{
    const filter_spec *f = NULL;
    for (size_t i = 0; i < N_FILTERS; i++)
        if (FILTERS[i].in_rate == in_rate)
            f = &FILTERS[i];
    if (!f || !(bits == 16 || bits == 18 || bits == 20 || bits == 24) ||
        !(atten_db >= 0.0 && atten_db <= 60.0))
        return -1;

    memset(d, 0, sizeof *d);
    if (atten_db == 0.0) {
        memcpy(d->taps, f->taps, f->side * sizeof *f->taps);
        d->centre = f->centre;
    } else {                       /* both halves share each tap: still symmetric */
        const double g = pow(10.0, -atten_db / 20.0);
        for (uint32_t k = 0; k < f->side; k++)
            d->taps[k] = (int32_t)lrint(f->taps[k] * g);
        d->centre = (int32_t)lrint(f->centre * g);
    }
    d->side = f->side;
    d->hist = 2 * f->side;
    d->decim = f->decim;
    d->bits = bits;
    d->shift = ACC_FRAC + 1 - bits;
    d->rng[0] = seed ^ UINT64_C(0x9e3779b97f4a7c15);
    d->rng[1] = seed * UINT64_C(0xbf58476d1ce4e5b9) + 1;
    for (int i = 0; i < 16; i++)
        next_random(d->rng);
    return 0;
}

size_t decim_process(decimator *d, const int32_t *in, size_t frames, int32_t *out)
{
    size_t made = 0;
    int32_t *const fresh = d->buf + 2 * d->hist;

    while (frames) {
        const size_t n = frames < DECIM_BLOCK ? frames : DECIM_BLOCK;
        for (size_t i = 0; i < 2 * n; i++)
            fresh[i] = in[i] >> 8;

        size_t i = d->skip;
        for (; i < n; i += d->decim) {
            int64_t acc[2];
            /* newest frame used is i; the centre is side frames older */
            fir_stereo(fresh + 2 * i - 2 * (size_t)d->side, d->taps, d->side,
                       d->centre, acc);
            out[2 * made] = quantise(d, acc[0]);
            out[2 * made + 1] = quantise(d, acc[1]);
            made++;
        }
        d->skip = (uint32_t)(i - n);

        memmove(d->buf, d->buf + 2 * n, 2 * d->hist * sizeof *d->buf);
        in += 2 * n;
        frames -= n;
    }
    return made;
}
