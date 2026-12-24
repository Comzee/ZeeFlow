/* SPDX-License-Identifier: MIT */
/* bench_kernels.c: speed of FIR dot-product kernels (plain, SIMD, compensated) and of a 7th-order delta-sigma
 * modulator loop (scalar, several independent streams interleaved, SIMD across streams; double and float).
 *
 * Build: gcc -O3 -march=x86-64-v3 -ffp-contract=off -o bench_kernels bench_kernels.c -lm
 *   (x86-64-v3 = AVX2 + FMA; contraction off so only the explicit FMA intrinsics fuse)
 * Run:   ./bench_kernels > bench_kernels.out     (about a minute, < 100 MB)
 *
 * Part A: one dot product of n taps, repeated; GMAC/s = n / time. n = 65,536 (one polyphase branch of a
 *   1,048,576-tap x16 filter; 1 MB of taps + data, L2-sized) and n = 1,048,576 (16 MB, beyond L2).
 *   Needed for direct-form 2^20-tap x16 at 705.6 kHz: 65,536 MAC x 705,600 = 46.2 GMAC/s per channel.
 * Part B: 7th-order 1-bit modulator, error-feedback form, NTF = monic Butterworth highpass, H_inf = 1.5.
 *   ns per output sample per stream; DSD256 = 11.29 MHz, DSD512 = 22.58 MHz, DSD1024 = 45.16 MHz.
 */
#include <immintrin.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }
static volatile double sink;

/* ---------- Part A: dot products ---------- */
static double dot_scalar(const double *h, const double *x, long n) {
    double s = 0; for (long i = 0; i < n; i++) s += h[i] * x[i]; return s;
}
static double dot_avx2(const double *h, const double *x, long n) { /* 4 accumulators x 4 lanes, FMA */
    __m256d a0 = _mm256_setzero_pd(), a1 = a0, a2 = a0, a3 = a0;
    for (long i = 0; i < n; i += 16) {
        a0 = _mm256_fmadd_pd(_mm256_loadu_pd(h + i), _mm256_loadu_pd(x + i), a0);
        a1 = _mm256_fmadd_pd(_mm256_loadu_pd(h + i + 4), _mm256_loadu_pd(x + i + 4), a1);
        a2 = _mm256_fmadd_pd(_mm256_loadu_pd(h + i + 8), _mm256_loadu_pd(x + i + 8), a2);
        a3 = _mm256_fmadd_pd(_mm256_loadu_pd(h + i + 12), _mm256_loadu_pd(x + i + 12), a3);
    }
    __m256d a = _mm256_add_pd(_mm256_add_pd(a0, a1), _mm256_add_pd(a2, a3));
    double t[4]; _mm256_storeu_pd(t, a); return (t[0] + t[1]) + (t[2] + t[3]);
}
static float dotf_avx2(const float *h, const float *x, long n) {
    __m256 a0 = _mm256_setzero_ps(), a1 = a0, a2 = a0, a3 = a0;
    for (long i = 0; i < n; i += 32) {
        a0 = _mm256_fmadd_ps(_mm256_loadu_ps(h + i), _mm256_loadu_ps(x + i), a0);
        a1 = _mm256_fmadd_ps(_mm256_loadu_ps(h + i + 8), _mm256_loadu_ps(x + i + 8), a1);
        a2 = _mm256_fmadd_ps(_mm256_loadu_ps(h + i + 16), _mm256_loadu_ps(x + i + 16), a2);
        a3 = _mm256_fmadd_ps(_mm256_loadu_ps(h + i + 24), _mm256_loadu_ps(x + i + 24), a3);
    }
    __m256 a = _mm256_add_ps(_mm256_add_ps(a0, a1), _mm256_add_ps(a2, a3));
    float t[8]; _mm256_storeu_ps(t, a); float s = 0; for (int k = 0; k < 8; k++) s += t[k]; return s;
}
/* Kahan-compensated, 2 x 4 lanes */
static double dot_kahan_avx2(const double *h, const double *x, long n) {
    __m256d s0 = _mm256_setzero_pd(), c0 = s0, s1 = s0, c1 = s0;
    for (long i = 0; i < n; i += 8) {
        __m256d y0 = _mm256_fmsub_pd(_mm256_loadu_pd(h + i), _mm256_loadu_pd(x + i), c0);
        __m256d t0 = _mm256_add_pd(s0, y0); c0 = _mm256_sub_pd(_mm256_sub_pd(t0, s0), y0); s0 = t0;
        __m256d y1 = _mm256_fmsub_pd(_mm256_loadu_pd(h + i + 4), _mm256_loadu_pd(x + i + 4), c1);
        __m256d t1 = _mm256_add_pd(s1, y1); c1 = _mm256_sub_pd(_mm256_sub_pd(t1, s1), y1); s1 = t1;
    }
    double a[4], b[4], c[4], d[4];
    _mm256_storeu_pd(a, s0); _mm256_storeu_pd(b, s1); _mm256_storeu_pd(c, c0); _mm256_storeu_pd(d, c1);
    double s = 0; for (int k = 0; k < 4; k++) s += (a[k] + b[k]) - (c[k] + d[k]); return s;
}
/* Dot2 (Ogita-Rump-Oishi) with TwoProductFMA and TwoSum, 2 x 4 lanes */
static double dot2_avx2(const double *h, const double *x, long n) {
    __m256d p0 = _mm256_setzero_pd(), e0 = p0, p1 = p0, e1 = p0;
    for (long i = 0; i < n; i += 8) {
        __m256d a = _mm256_loadu_pd(h + i), b = _mm256_loadu_pd(x + i);
        __m256d hh = _mm256_mul_pd(a, b), r = _mm256_fmsub_pd(a, b, hh);
        __m256d s = _mm256_add_pd(p0, hh), z = _mm256_sub_pd(s, p0);
        __m256d q = _mm256_add_pd(_mm256_sub_pd(p0, _mm256_sub_pd(s, z)), _mm256_sub_pd(hh, z));
        p0 = s; e0 = _mm256_add_pd(e0, _mm256_add_pd(q, r));
        a = _mm256_loadu_pd(h + i + 4); b = _mm256_loadu_pd(x + i + 4);
        hh = _mm256_mul_pd(a, b); r = _mm256_fmsub_pd(a, b, hh);
        s = _mm256_add_pd(p1, hh); z = _mm256_sub_pd(s, p1);
        q = _mm256_add_pd(_mm256_sub_pd(p1, _mm256_sub_pd(s, z)), _mm256_sub_pd(hh, z));
        p1 = s; e1 = _mm256_add_pd(e1, _mm256_add_pd(q, r));
    }
    double a[4], b[4], c[4], d[4];
    _mm256_storeu_pd(a, p0); _mm256_storeu_pd(b, p1); _mm256_storeu_pd(c, e0); _mm256_storeu_pd(d, e1);
    double s = 0, e = 0; for (int k = 0; k < 4; k++) { s += a[k] + b[k]; e += c[k] + d[k]; } return s + e;
}

typedef double (*dotfn)(const double *, const double *, long);
static double bench_dot(dotfn f, const double *h, const double *x, long n) {
    double best = 1e30;
    for (int r = 0; r < 7; r++) {
        int reps = (int)fmax(1, 2e7 / n);
        double t0 = now(); double s = 0;
        for (int k = 0; k < reps; k++) s += f(h, x + (k & 7), n);
        double dt = (now() - t0) / reps; sink = s;
        if (dt < best) best = dt;
    }
    return n / best * 1e-9;
}
static double bench_dotf(const float *h, const float *x, long n) {
    double best = 1e30;
    for (int r = 0; r < 7; r++) {
        int reps = (int)fmax(1, 2e7 / n);
        double t0 = now(); double s = 0;
        for (int k = 0; k < reps; k++) s += dotf_avx2(h, x + 8 * (k & 7), n);
        double dt = (now() - t0) / reps; sink = s;
        if (dt < best) best = dt;
    }
    return n / best * 1e-9;
}

/* ---------- Part B: modulator ---------- */
/* 7th-order NTF = monic highpass Butterworth with H_inf = 1.5 (Lee's rule; designed by the companion ntf7 step,
 * coefficients below), all zeros at DC; error-feedback form with the NTF as 4 transposed-DF2 second-order
 * sections (b0 = a0 = 1): v = u + sum_s z1_s, y = sign(v), e = y - v, then the sections are clocked with e.
 * This is the same nonlinear system as any CIFB/CRFB loop with this NTF and STF = 1. */
#define NSEC 4
static const double SOS[NSEC][4] = { /* b1, b2, a1, a2 */
    {-1, 0, -0.83433764772127927, 0},
    {-2, 1, -1.6941671306887391, 0.72203039936096958},
    {-2, 1, -1.7699277079294824, 0.79903697959644926},
    {-2, 1, -1.892201937961562, 0.9233222035035481}};

#define DEF_MOD_LANES(NAME, T, W)                                                                     \
    static long NAME(const T *u, signed char *out, long n, double *vmax) {                            \
        T z[NSEC][2][W]; memset(z, 0, sizeof z); long ones = 0; T vm = 0;                             \
        for (long k = 0; k < n; k++) {                                                                \
            T x[W];                                                                                   \
            for (int w = 0; w < W; w++) {                                                             \
                T v = u[k * W + w] + z[0][0][w] + z[1][0][w] + z[2][0][w] + z[3][0][w];              \
                T y = v >= 0 ? (T)1 : (T)-1;                                                          \
                vm = fabs((double)v) > vm ? (T)fabs((double)v) : vm;                                  \
                x[w] = y - v; out[k * W + w] = (signed char)y; ones += y > 0;                         \
            }                                                                                         \
            for (int s = 0; s < NSEC; s++)                                                            \
                for (int w = 0; w < W; w++) {                                                         \
                    T yy = x[w] + z[s][0][w];                                                         \
                    z[s][0][w] = (T)SOS[s][0] * x[w] - (T)SOS[s][2] * yy + z[s][1][w];                \
                    z[s][1][w] = (T)SOS[s][1] * x[w] - (T)SOS[s][3] * yy;                             \
                    x[w] = yy;                                                                        \
                }                                                                                     \
        }                                                                                             \
        *vmax = vm; return ones;                                                                      \
    }
DEF_MOD_LANES(mod_d1, double, 1)
DEF_MOD_LANES(mod_d2, double, 2)
DEF_MOD_LANES(mod_d4, double, 4)
DEF_MOD_LANES(mod_d8, double, 8)
DEF_MOD_LANES(mod_f8, float, 8)
DEF_MOD_LANES(mod_f16, float, 16)

int main(void) {
    printf("# bench_kernels.c on this machine (one thread)\n# Part A: dot products, GMAC/s (higher is better)\n");
    printf("%-34s %14s %14s\n", "kernel", "n=65536", "n=1048576");
    long nmax = 1 << 20;
    double *h = aligned_alloc(64, (nmax + 64) * 8), *x = aligned_alloc(64, (nmax + 64) * 8);
    float *hf = aligned_alloc(64, (nmax + 128) * 4), *xf = aligned_alloc(64, (nmax + 128) * 4);
    for (long i = 0; i < nmax + 64; i++) { h[i] = sin(0.001 * i) / (1 + i % 13); x[i] = cos(0.0013 * i); }
    for (long i = 0; i < nmax + 128; i++) { hf[i] = (float)sin(0.001 * i); xf[i] = (float)cos(0.0013 * i); }
    struct { const char *name; dotfn f; } ks[] = {
        {"f64 scalar, one accumulator", dot_scalar}, {"f64 AVX2 FMA, 16 lanes", dot_avx2},
        {"f64 AVX2 Kahan, 8 lanes", dot_kahan_avx2}, {"f64 AVX2 Dot2 (ORO), 8 lanes", dot2_avx2}};
    for (int k = 0; k < 4; k++)
        printf("%-34s %14.2f %14.2f\n", ks[k].name, bench_dot(ks[k].f, h, x, 65536), bench_dot(ks[k].f, h, x, nmax));
    printf("%-34s %14.2f %14.2f\n", "f32 AVX2 FMA, 32 lanes", bench_dotf(hf, xf, 65536), bench_dotf(hf, xf, nmax));
    fflush(stdout);

    printf("\n# Part B: 7th-order 1-bit modulator loop, ns per output sample per stream (lower is better)\n");
    long n = 1 << 22;
    double *u = malloc(sizeof(double) * n * 8); float *uf = malloc(sizeof(float) * n * 16);
    signed char *out = malloc(n * 16);
    for (long i = 0; i < n * 8; i++) u[i] = 0.25 * sin(1e-4 * (i / 8));
    for (long i = 0; i < n * 16; i++) uf[i] = 0.25f * sinf(1e-4f * (float)(i / 16));
    struct { const char *name; int W; } ms[] = {{"f64 scalar, 1 stream", 1}, {"f64, 2 streams interleaved", 2},
        {"f64, 4 streams (AVX2 width)", 4}, {"f64, 8 streams", 8}, {"f32, 8 streams (AVX2 width)", 8}, {"f32, 16 streams", 16}};
    for (int m = 0; m < 6; m++) {
        double best = 1e30, vmax = 0; long ones = 0;
        for (int r = 0; r < 3; r++) {
            double t0 = now();
            switch (m) {
            case 0: ones = mod_d1(u, out, n, &vmax); break;
            case 1: ones = mod_d2(u, out, n, &vmax); break;
            case 2: ones = mod_d4(u, out, n, &vmax); break;
            case 3: ones = mod_d8(u, out, n, &vmax); break;
            case 4: ones = mod_f8(uf, out, n, &vmax); break;
            case 5: ones = mod_f16(uf, out, n, &vmax); break;
            }
            double dt = now() - t0; if (dt < best) best = dt;
        }
        double ns = best / n / ms[m].W * 1e9;
        printf("%-30s %7.2f ns/sample/stream  -> streams per core at DSD256 %.1f, DSD512 %.1f, DSD1024 %.1f  (ones %.3f, max|v| %.2f)\n",
               ms[m].name, ns, 1e9 / ns / 11.2896e6, 1e9 / ns / 22.5792e6, 1e9 / ns / 45.1584e6,
               (double)ones / n / ms[m].W, vmax);
        fflush(stdout);
    }
    return 0;
}
