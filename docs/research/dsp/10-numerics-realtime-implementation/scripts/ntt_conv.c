/* SPDX-License-Identifier: MIT */
/* ntt_conv.c: throughput of an exact (integer) overlap-save convolver built on three 30-bit-class NTT primes,
 * against which the binary64 FFTW convolver of bench_fft.c is compared.
 *
 * Plain scalar C, radix-2, Montgomery multiplication (R = 2^32), forward transform decimation-in-frequency without
 * bit reversal, inverse decimation-in-time (so the pointwise product works in bit-reversed order and no permutation
 * is needed), 1/K folded into the stored filter spectrum, Garner CRT to a signed 128-bit integer. No SIMD, no
 * cache blocking: an upper bound on what a tuned implementation would cost.
 *
 * Check: at K = 4096 the block's outputs are compared with a direct __int128 convolution (must be identical).
 * Timing: per overlap-save block of K = 2^21 and 2^22 (N = 2^20 taps of 47-bit integers, 24-bit input),
 * ns per output sample = block time / (K - N + 1). The x16 zero-stuffing is not exploited (as in bench_fft Part B's
 * plain OLS row).
 *
 * Build: gcc -O3 -march=x86-64-v3 -o ntt_conv ntt_conv.c
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef unsigned __int128 u128;
typedef __int128 i128;

typedef struct { uint32_t p, pinv_neg, r2; } mont_t;  /* pinv_neg = -p^-1 mod 2^32, r2 = 2^64 mod p */

static inline uint32_t mredc(const mont_t *m, uint64_t t) {
    uint32_t q = (uint32_t)t * m->pinv_neg;
    uint64_t u = (t + (uint64_t)q * m->p) >> 32;
    return u >= m->p ? (uint32_t)(u - m->p) : (uint32_t)u;
}
static inline uint32_t mmul(const mont_t *m, uint32_t a, uint32_t b) { return mredc(m, (uint64_t)a * b); }
static inline uint32_t to_m(const mont_t *m, uint32_t a) { return mmul(m, a, m->r2); }
static inline uint32_t from_m(const mont_t *m, uint32_t a) { return mredc(m, a); }
static inline uint32_t addm(uint32_t a, uint32_t b, uint32_t p) { uint32_t s = a + b; return s >= p ? s - p : s; }
static inline uint32_t subm(uint32_t a, uint32_t b, uint32_t p) { return a >= b ? a - b : a + p - b; }

static uint64_t powmod(uint64_t b, uint64_t e, uint64_t p) {
    uint64_t r = 1; b %= p;
    while (e) { if (e & 1) r = r * b % p; b = b * b % p; e >>= 1; }
    return r;
}
static mont_t mk(uint32_t p) {
    mont_t m; m.p = p;
    uint32_t inv = 1; for (int i = 0; i < 5; i++) inv *= 2 - p * inv;  /* Newton: p^-1 mod 2^32 */
    m.pinv_neg = -inv;
    m.r2 = (uint32_t)(((u128)1 << 64) % p);
    return m;
}

/* twiddles: tw[len + j] = w_{2len}^j in Montgomery form, for len = 1, 2, 4, ..., K/2 */
static void make_tw(const mont_t *m, uint32_t g, int K, int inverse, uint32_t *tw) {
    for (int len = 1; len < K; len <<= 1) {
        uint64_t w = powmod(g, (m->p - 1) / (2 * (uint64_t)len), m->p);
        if (inverse) w = powmod(w, m->p - 2, m->p);
        uint64_t c = 1;
        for (int j = 0; j < len; j++) { tw[len + j] = to_m(m, (uint32_t)c); c = c * w % m->p; }
    }
}
static void ntt_dif(const mont_t *m, uint32_t *a, int K, const uint32_t *tw) {
    const uint32_t p = m->p;
    for (int len = K >> 1; len >= 1; len >>= 1)
        for (int i = 0; i < K; i += 2 * len)
            for (int j = 0; j < len; j++) {
                uint32_t x = a[i + j], y = a[i + j + len];
                a[i + j] = addm(x, y, p);
                a[i + j + len] = mmul(m, subm(x, y, p), tw[len + j]);
            }
}
static void ntt_dit(const mont_t *m, uint32_t *a, int K, const uint32_t *tw) {
    const uint32_t p = m->p;
    for (int len = 1; len < K; len <<= 1)
        for (int i = 0; i < K; i += 2 * len)
            for (int j = 0; j < len; j++) {
                uint32_t x = a[i + j], y = mmul(m, a[i + j + len], tw[len + j]);
                a[i + j] = addm(x, y, p);
                a[i + j + len] = subm(x, y, p);
            }
}
static inline uint32_t smod(int64_t v, uint32_t p) { int64_t r = v % (int64_t)p; return (uint32_t)(r < 0 ? r + p : r); }

#define NP 3
static const uint32_t PR[NP] = {998244353u, 469762049u, 167772161u};
static mont_t M[NP];
static uint32_t *TWF[NP], *TWI[NP], *H[NP], *X[NP];
static i128 Mprod;
static uint64_t inv01, inv012;  /* p0^-1 mod p1, (p0 p1)^-1 mod p2 */

static void setup(int K, const int64_t *h, int N) {
    for (int k = 0; k < NP; k++) {
        M[k] = mk(PR[k]);
        TWF[k] = aligned_alloc(64, sizeof(uint32_t) * K); TWI[k] = aligned_alloc(64, sizeof(uint32_t) * K);
        H[k] = aligned_alloc(64, sizeof(uint32_t) * K); X[k] = aligned_alloc(64, sizeof(uint32_t) * K);
        make_tw(&M[k], 3, K, 0, TWF[k]); make_tw(&M[k], 3, K, 1, TWI[k]);
        uint32_t kinv = to_m(&M[k], (uint32_t)powmod(K, PR[k] - 2, PR[k]));
        for (int i = 0; i < K; i++) H[k][i] = i < N ? to_m(&M[k], smod(h[i], PR[k])) : 0;
        ntt_dif(&M[k], H[k], K, TWF[k]);
        for (int i = 0; i < K; i++) H[k][i] = mmul(&M[k], H[k][i], kinv);
    }
    inv01 = powmod(PR[0], PR[1] - 2, PR[1]);
    inv012 = powmod((uint64_t)PR[0] * PR[1] % PR[2], PR[2] - 2, PR[2]);
    Mprod = (i128)PR[0] * PR[1] * PR[2];
}
static void freeall(void) { for (int k = 0; k < NP; k++) { free(TWF[k]); free(TWI[k]); free(H[k]); free(X[k]); } }

/* one overlap-save block: x holds K input samples; out receives K - N + 1 exact outputs */
static void block(const int32_t *x, int K, int N, i128 *out) {
    for (int k = 0; k < NP; k++) {
        const mont_t *m = &M[k];
        uint32_t *a = X[k];
        for (int i = 0; i < K; i++) a[i] = to_m(m, smod(x[i], m->p));
        ntt_dif(m, a, K, TWF[k]);
        for (int i = 0; i < K; i++) a[i] = mmul(m, a[i], H[k][i]);
        ntt_dit(m, a, K, TWI[k]);
    }
    const uint64_t p0 = PR[0], p1 = PR[1], p2 = PR[2];
    for (int i = N - 1; i < K; i++) {
        uint64_t r0 = from_m(&M[0], X[0][i]), r1 = from_m(&M[1], X[1][i]), r2 = from_m(&M[2], X[2][i]);
        uint64_t t1 = (r1 + p1 - r0 % p1) % p1 * inv01 % p1;           /* x = r0 + p0 t1 + p0 p1 t2 */
        uint64_t v01 = (r0 + p0 * t1) % p2;
        uint64_t t2 = (r2 + p2 - v01) % p2 * inv012 % p2;
        i128 v = (i128)r0 + (i128)p0 * t1 + (i128)p0 * p1 * t2;
        if (v > Mprod / 2) v -= Mprod;
        out[i - (N - 1)] = v;
    }
}

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }
static uint64_t rs = 0x9E3779B97F4A7C15ull;
static uint64_t rnd(void) { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; return rs; }

int main(void) {
    printf("# ntt_conv.c: exact three-prime NTT overlap-save convolver, plain scalar C, one thread\n");
    /* correctness */
    {
        int K = 4096, N = 1024;
        int64_t *h = malloc(sizeof(int64_t) * N); int32_t *x = malloc(sizeof(int32_t) * K);
        i128 *out = malloc(sizeof(i128) * K);
        for (int i = 0; i < N; i++) h[i] = (int64_t)(rnd() >> 17) - ((int64_t)1 << 46);  /* 47-bit signed */
        for (int i = 0; i < K; i++) x[i] = (int32_t)(rnd() >> 40) - (1 << 23);               /* 24-bit signed */
        setup(K, h, N);
        block(x, K, N, out);
        long bad = 0;
        for (int i = N - 1; i < K; i++) {
            i128 s = 0; for (int j = 0; j < N; j++) s += (i128)h[j] * x[i - j];
            if (s != out[i - (N - 1)]) bad++;
        }
        printf("check K=4096 N=1024 (47-bit taps, 24-bit input, |y| up to ~2^80): %ld of %d outputs differ from direct int128\n",
               bad, K - N + 1);
        freeall(); free(h); free(x); free(out);
    }
    for (int lg = 21; lg <= 22; lg++) {
        int K = 1 << lg, N = 1 << 20;
        int64_t *h = malloc(sizeof(int64_t) * N); int32_t *x = malloc(sizeof(int32_t) * K);
        i128 *out = malloc(sizeof(i128) * K);
        for (int i = 0; i < N; i++) h[i] = (int64_t)(rnd() >> 17) - ((int64_t)1 << 46);
        for (int i = 0; i < K; i++) x[i] = (int32_t)(rnd() >> 40) - (1 << 23);
        setup(K, h, N);
        double best = 1e9, tf = 1e9;
        for (int r = 0; r < 3; r++) {
            double t0 = now(); block(x, K, N, out); double t = now() - t0; if (t < best) best = t;
            t0 = now(); ntt_dif(&M[0], X[0], K, TWF[0]); t = now() - t0; if (t < tf) tf = t;
        }
        int B = K - N + 1;
        printf("K=2^%d N=2^20: block %.1f ms (one forward NTT, one prime: %.1f ms), %.1f ns per output sample, %.0fx real time at 705.6 kHz\n",
               lg, best * 1e3, tf * 1e3, best / B * 1e9, 1.0 / (best / B * 705600.0));
        freeall(); free(h); free(x); free(out);
    }
    return 0;
}
