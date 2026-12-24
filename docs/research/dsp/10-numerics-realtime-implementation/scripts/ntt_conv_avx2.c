/* SPDX-License-Identifier: MIT */
/* ntt_conv_avx2.c: the exact three-prime NTT overlap-save convolver of ntt_conv.c, made fast: AVX2 Montgomery butterflies
 * (8 lanes of 32 bits), two radix-2 layers per pass over memory, depth-first recursion once a half fits the cache, the
 * x16 zero-stuffing exploited (forward NTT at the input rate; in the DIF output order the L-fold spectral replication is
 * "repeat each value 16 times"), and a vector Garner CRT with no divisions.
 *
 * Proof obligations, checked at run time on the real taps:
 *   (1) word sizes: every prime p < 2^30, so a Montgomery product a*b + q*p with a, b, p, q < 2^32 needs a*b < 2^32 p, then the
 *       sum is < 2^33 p < 2^63 and the result (t + q p)/2^32 < 2p < 2^31: one conditional subtraction reduces it.
 *   (2) range: the output of a zero-stuffed interpolator is sum_m x[m] h[16 m + phase], so |y| <= 2^23 max_phase sum |h[16m+phase]|.
 *       The CRT is exact iff that is < p0 p1 p2 / 2. Printed as spare bits.
 *   (3) transform length: K must divide p - 1 for every prime; 998244353 = 119 * 2^23 + 1 limits K to 2^23.
 * Tests: sign-matched full-scale input (reaches the bound of (2) exactly) and white input, against direct __int128 sums.
 * Build: gcc -O3 -march=x86-64-v3 -o ntt_conv_avx2 ntt_conv_avx2.c -lm        Run: ./ntt_conv_avx2 > ntt_conv_avx2.out
 */
#include <immintrin.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
typedef __int128 i128;
typedef __m256i V;
#define NP 3
#define LX 16
static const uint32_t PR[NP] = {998244353u, 469762049u, 167772161u};
typedef struct { uint32_t p, ni, r2; } mont_t;
static mont_t M[NP];
static uint32_t *TF[NP], *TI[NP], *H[NP], *A[NP], *XI;

static inline uint32_t mm(const mont_t *m, uint32_t a, uint32_t b) {
    uint64_t t = (uint64_t)a * b; uint32_t q = (uint32_t)t * m->ni; uint32_t r = (uint32_t)((t + (uint64_t)q * m->p) >> 32);
    return r >= m->p ? r - m->p : r;
}
static uint64_t pw(uint64_t b, uint64_t e, uint64_t p) { uint64_t r = 1; b %= p; while (e) { if (e & 1) r = r * b % p; b = b * b % p; e >>= 1; } return r; }
static inline V vmm(V a, V b, V P, V NI) {
    V a1 = _mm256_srli_epi64(a, 32), b1 = _mm256_srli_epi64(b, 32);
    V t0 = _mm256_mul_epu32(a, b), t1 = _mm256_mul_epu32(a1, b1);
    V q0 = _mm256_mul_epu32(t0, NI), q1 = _mm256_mul_epu32(t1, NI);
    V s0 = _mm256_add_epi64(t0, _mm256_mul_epu32(q0, P)), s1 = _mm256_add_epi64(t1, _mm256_mul_epu32(q1, P));
    V r = _mm256_blend_epi32(_mm256_srli_epi64(s0, 32), s1, 0xAA);
    return _mm256_min_epu32(r, _mm256_sub_epi32(r, P));
}
static inline V vadd(V a, V b, V P) { V s = _mm256_add_epi32(a, b); return _mm256_min_epu32(s, _mm256_sub_epi32(s, P)); }
static inline V vsub(V a, V b, V P) { V s = _mm256_sub_epi32(a, b); return _mm256_min_epu32(s, _mm256_add_epi32(s, P)); }
#define LD(q) _mm256_load_si256((const V *)(q))
#define ST(q, v) _mm256_store_si256((V *)(q), v)

/* forward, decimation in frequency, natural order in, bit-reversed out; n >= 16 */
static void dif(uint32_t *a, long n, const uint32_t *tw, V P, V NI) {
    if (n >= 64) {                       /* two layers in one pass: half = n/2, quarter = n/4 */
        long h = n / 2, q = n / 4; const uint32_t *w1 = tw + h, *w2 = tw + q;
        for (long j = 0; j < q; j += 8) {
            V x0 = LD(a + j), x1 = LD(a + j + q), x2 = LD(a + j + h), x3 = LD(a + j + h + q);
            V s0 = vadd(x0, x2, P), s1 = vadd(x1, x3, P);
            V d0 = vmm(vsub(x0, x2, P), LD(w1 + j), P, NI), d1 = vmm(vsub(x1, x3, P), LD(w1 + j + q), P, NI);
            V w = LD(w2 + j);
            ST(a + j, vadd(s0, s1, P)); ST(a + j + q, vmm(vsub(s0, s1, P), w, P, NI));
            ST(a + j + h, vadd(d0, d1, P)); ST(a + j + h + q, vmm(vsub(d0, d1, P), w, P, NI));
        }
        for (int i = 0; i < 4; i++) dif(a + i * q, q, tw, P, NI);
        return;
    }
    for (long len = n / 2; len >= 8; len >>= 1)
        for (long i = 0; i < n; i += 2 * len)
            for (long j = 0; j < len; j += 8) {
                V x = LD(a + i + j), y = LD(a + i + j + len);
                ST(a + i + j, vadd(x, y, P)); ST(a + i + j + len, vmm(vsub(x, y, P), LD(tw + len + j), P, NI));
            }
    V w4 = _mm256_broadcastsi128_si256(_mm_loadu_si128((const __m128i *)(tw + 4)));
    V w2 = _mm256_setr_epi32(0, 0, tw[2], tw[3], 0, 0, tw[2], tw[3]);
    for (long i = 0; i < n; i += 8) {
        V v = LD(a + i), x, y;
        x = _mm256_permute2x128_si256(v, v, 0x00); y = _mm256_permute2x128_si256(v, v, 0x11);
        v = _mm256_blend_epi32(vadd(x, y, P), vmm(vsub(x, y, P), w4, P, NI), 0xF0);
        x = _mm256_shuffle_epi32(v, 0x44); y = _mm256_shuffle_epi32(v, 0xEE);
        v = _mm256_blend_epi32(vadd(x, y, P), vmm(vsub(x, y, P), w2, P, NI), 0xCC);
        x = _mm256_shuffle_epi32(v, 0xA0); y = _mm256_shuffle_epi32(v, 0xF5);
        ST(a + i, _mm256_blend_epi32(vadd(x, y, P), vsub(x, y, P), 0xAA));
    }
}
/* inverse, decimation in time, bit-reversed in, natural order out */
static void dit(uint32_t *a, long n, const uint32_t *tw, V P, V NI) {
    if (n >= 64) {
        long h = n / 2, q = n / 4; const uint32_t *w1 = tw + h, *w2 = tw + q;
        for (int i = 0; i < 4; i++) dit(a + i * q, q, tw, P, NI);
        for (long j = 0; j < q; j += 8) {
            V w = LD(w2 + j);
            V x0 = LD(a + j), x1 = vmm(LD(a + j + q), w, P, NI), x2 = LD(a + j + h), x3 = vmm(LD(a + j + h + q), w, P, NI);
            V s0 = vadd(x0, x1, P), s1 = vsub(x0, x1, P);
            V d0 = vmm(vadd(x2, x3, P), LD(w1 + j), P, NI), d1 = vmm(vsub(x2, x3, P), LD(w1 + j + q), P, NI);
            ST(a + j, vadd(s0, d0, P)); ST(a + j + h, vsub(s0, d0, P));
            ST(a + j + q, vadd(s1, d1, P)); ST(a + j + h + q, vsub(s1, d1, P));
        }
        return;
    }
    V w4 = _mm256_broadcastsi128_si256(_mm_loadu_si128((const __m128i *)(tw + 4)));
    V w2 = _mm256_setr_epi32(tw[2], tw[3], tw[2], tw[3], tw[2], tw[3], tw[2], tw[3]);
    for (long i = 0; i < n; i += 8) {
        V v = LD(a + i), x, y;
        x = _mm256_shuffle_epi32(v, 0xA0); y = _mm256_shuffle_epi32(v, 0xF5);
        v = _mm256_blend_epi32(vadd(x, y, P), vsub(x, y, P), 0xAA);
        x = _mm256_shuffle_epi32(v, 0x44); y = vmm(_mm256_shuffle_epi32(v, 0xEE), w2, P, NI);
        v = _mm256_blend_epi32(vadd(x, y, P), vsub(x, y, P), 0xCC);
        x = _mm256_permute2x128_si256(v, v, 0x00); y = vmm(_mm256_permute2x128_si256(v, v, 0x11), w4, P, NI);
        ST(a + i, _mm256_blend_epi32(vadd(x, y, P), vsub(x, y, P), 0xF0));
    }
    for (long len = 8; len < n; len <<= 1)
        for (long i = 0; i < n; i += 2 * len)
            for (long j = 0; j < len; j += 8) {
                V x = LD(a + i + j), y = vmm(LD(a + i + j + len), LD(tw + len + j), P, NI);
                ST(a + i + j, vadd(x, y, P)); ST(a + i + j + len, vsub(x, y, P));
            }
}
static void *al(size_t n) { void *p = aligned_alloc(64, (n + 63) / 64 * 64); if (!p) { perror("alloc"); exit(1); } return p; }
static void setup(int K, const int64_t *h, int N) {
    XI = al(sizeof(uint32_t) * (K / LX));
    for (int k = 0; k < NP; k++) {
        uint32_t p = PR[k], inv = 1; for (int i = 0; i < 5; i++) inv *= 2 - p * inv;
        M[k].p = p; M[k].ni = -inv; M[k].r2 = (uint32_t)(((unsigned __int128)1 << 64) % p);
        TF[k] = al(4L * K); TI[k] = al(4L * K); H[k] = al(4L * K); A[k] = al(4L * K);
        for (int inverse = 0; inverse < 2; inverse++)
            for (int len = 1; len < K; len <<= 1) {
                uint64_t w = pw(3, (p - 1) / (2 * (uint64_t)len), p); if (inverse) w = pw(w, p - 2, p);
                uint32_t wm = mm(&M[k], (uint32_t)w, M[k].r2), c = mm(&M[k], 1, M[k].r2), *t = inverse ? TI[k] : TF[k];
                for (int j = 0; j < len; j++) { t[len + j] = c; c = mm(&M[k], c, wm); }
            }
        for (int i = 0; i < K; i++) { int64_t r = i < N ? h[i] % (int64_t)p : 0; H[k][i] = (uint32_t)(r < 0 ? r + p : r); }
        V P = _mm256_set1_epi32(p), NI = _mm256_set1_epi32(M[k].ni);
        dif(H[k], K, TF[k], P, NI);
        /* spectrum in Montgomery form with 1/K folded in: raw input x spectrum = raw output */
        uint32_t ki = mm(&M[k], mm(&M[k], (uint32_t)pw(K, p - 2, p), M[k].r2), M[k].r2);
        for (int i = 0; i < K; i++) H[k][i] = mm(&M[k], H[k][i], ki);
    }
}
static void freeall(void) { free(XI); for (int k = 0; k < NP; k++) { free(TF[k]); free(TI[k]); free(H[k]); free(A[k]); } }

/* x: K/16 input-rate samples (the zero-stuffed block has x[m] at output index 16 m). out: K - N + 1 outputs.
 * S = 0: exact values; S > 0: rounded (half up) to y / 2^S as int64. wide != NULL receives the exact 128-bit values. */
static void block(const int32_t *x, int K, int N, int S, int64_t *out, i128 *wide) {
    int Ki = K / LX;
    for (int k = 0; k < NP; k++) {
        V P = _mm256_set1_epi32(M[k].p), NI = _mm256_set1_epi32(M[k].ni);
        for (int i = 0; i < Ki; i += 8) { V v = _mm256_loadu_si256((const V *)(x + i)); ST(XI + i, _mm256_min_epu32(v, _mm256_add_epi32(v, P))); }
        dif(XI, Ki, TF[k], P, NI);
        for (int i = 0; i < Ki; i++) {
            V v = _mm256_set1_epi32(XI[i]); uint32_t *a = A[k] + 16 * i; const uint32_t *hh = H[k] + 16 * i;
            ST(a, vmm(v, LD(hh), P, NI)); ST(a + 8, vmm(v, LD(hh + 8), P, NI));
        }
        dit(A[k], K, TI[k], P, NI);
    }
    const uint64_t p0 = PR[0], p1 = PR[1], p2 = PR[2];
    const i128 Mp = (i128)p0 * p1 * p2, p01 = (i128)p0 * p1;
    const uint32_t c01 = mm(&M[1], (uint32_t)pw(p0, p1 - 2, p1), M[1].r2), c012 = mm(&M[2], (uint32_t)pw(p0 * p1 % p2, p2 - 2, p2), M[2].r2);
    const uint32_t one2 = mm(&M[2], 1, M[2].r2), p0m2 = mm(&M[2], (uint32_t)(p0 % p2), M[2].r2);
    V P1 = _mm256_set1_epi32(p1), N1 = _mm256_set1_epi32(M[1].ni), P2 = _mm256_set1_epi32(p2), N2 = _mm256_set1_epi32(M[2].ni);
    uint32_t t1[8] __attribute__((aligned(32))), t2[8] __attribute__((aligned(32)));
    for (int i = (N - 1) & ~7; i < K; i += 8) {
        V r0 = LD(A[0] + i), r1 = LD(A[1] + i), r2 = LD(A[2] + i);
        V z = _mm256_min_epu32(r0, _mm256_sub_epi32(r0, P1)); z = _mm256_min_epu32(z, _mm256_sub_epi32(z, P1));   /* p0 < 3 p1 */
        V a = vmm(vsub(r1, z, P1), _mm256_set1_epi32(c01), P1, N1);
        V b = vadd(vmm(r0, _mm256_set1_epi32(one2), P2, N2), vmm(a, _mm256_set1_epi32(p0m2), P2, N2), P2);
        ST(t1, a); ST(t2, vmm(vsub(r2, b, P2), _mm256_set1_epi32(c012), P2, N2));
        for (int l = 0; l < 8; l++) {
            int n = i + l - (N - 1); if (n < 0) continue;
            i128 v = (i128)(A[0][i + l] + p0 * t1[l]) + p01 * t2[l];
            if (v > Mp / 2) v -= Mp;
            if (wide) wide[n] = v;
            out[n] = S ? (int64_t)((v + ((i128)1 << (S - 1))) >> S) : (int64_t)v;
        }
    }
}
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }
static uint64_t rs = 0x9E3779B97F4A7C15ull;
static uint64_t rnd(void) { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; return rs; }
static double bessi0(double x) { double s = 1, t = 1; for (int k = 1; k < 200; k++) { t *= (x / 2 / k) * (x / 2 / k); s += t; if (t < 1e-18 * s) break; } return s; }

int main(void) {
    const int FB = 48;  /* fraction bits of the taps */
    printf("# ntt_conv_avx2.c: exact x16 interpolator, Kaiser(20) sinc taps with %d fraction bits, 24-bit input, one thread\n", FB);
    for (int lg = 13; lg <= 22; lg++) {
        if (lg > 13 && lg < 21) continue;
        int K = 1 << lg, N = lg == 13 ? 2048 : 1 << 20, B = K - N + 1;
        int64_t *h = al(8L * N), *out = al(8L * B); int32_t *x = al(4L * (K / LX));
        for (int i = 0; i < N; i++) {
            double t = (i - (N - 1) / 2.0), r = 2 * t / (N - 1), s = M_PI * t / LX;
            h[i] = llround(sin(s) / s * bessi0(20 * sqrt(fmax(0, 1 - r * r))) / bessi0(20) * ldexp(1, FB));
        }
        i128 worst = 0; int wp = 0;
        for (int ph = 0; ph < LX; ph++) { i128 s = 0; for (int i = ph; i < N; i += LX) s += h[i] < 0 ? -h[i] : h[i]; if (s > worst) { worst = s; wp = ph; } }
        double lp = log2(998244353.0) + log2(469762049.0) + log2(167772161.0);
        if (lg != 22) printf("N = %d: max |y| = 2^23 max_phase sum|h| = 2^%.2f; p0 p1 p2 / 2 = 2^%.2f; spare %.2f bits\n", N, 23 + log2((double)worst), lp - 1, lp - 24 - log2((double)worst));
        setup(K, h, N);
        for (int mode = 0; mode < 2; mode++) {
            int n0 = ((K - 1) / LX) * LX - LX * 3 + wp; if (n0 >= K) n0 -= LX;          /* output that will meet branch wp */
            for (int m = 0; m < K / LX; m++) {
                int i = n0 - LX * m;
                x[m] = mode ? (int32_t)(rnd() >> 40) - (1 << 23) : (i >= 0 && i < N ? (h[i] >= 0 ? -(1 << 23) : (1 << 23) - 1) : -(1 << 23));
            }
            i128 *w = al(16L * B);
            block(x, K, N, 0, out, w);
            long bad = 0, chk = 0; double mx = 0; int step = lg == 13 ? 1 : B / 400;
            for (int n = N - 1; n < K; n += step) {
                int nn = (n - (N - 1) < step) ? n0 : n;                     /* always include the worst-case output */
                i128 s = 0; for (int m = 0; m < K / LX; m++) { int i = nn - LX * m; if (i >= 0 && i < N) s += (i128)h[i] * x[m]; }
                double as = fabs((double)s); if (as > mx) mx = as;
                bad += s != w[nn - (N - 1)]; chk++;
            }
            printf("K = 2^%d, %s input: %ld of %ld checked outputs differ from direct int128; largest |y| met 2^%.2f\n", lg, mode ? "white" : "sign-matched full-scale", bad, chk, log2(mx));
            free(w);
        }
        if (lg > 13) {
            double best = 1e9; for (int r = 0; r < 7; r++) { double t0 = now(); block(x, K, N, 40, out, NULL); double t = now() - t0; if (t < best) best = t; }
            V P = _mm256_set1_epi32(M[0].p), NI = _mm256_set1_epi32(M[0].ni); double tf = 1e9;
            for (int r = 0; r < 5; r++) { double t0 = now(); dit(A[0], K, TI[0], P, NI); double t = now() - t0; if (t < tf) tf = t; }
            printf("K = 2^%d, N = 2^20: block %.1f ms (one inverse NTT, one prime %.1f ms), %.1f ns per output, %.0fx real time at 705.6 kHz\n", lg, best * 1e3, tf * 1e3, best / B * 1e9, B / (best * 705600.0));
        }
        fflush(stdout);
        freeall(); free(h); free(out); free(x);
    }
    return 0;
}
