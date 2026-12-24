/* SPDX-License-Identifier: MIT */
/* What can this machine carry? One core, 64-bit floating point, no library needed.
 *   cc -O3 -march=native -o bench bench.c -lm && ./bench            (ARM boards and PCs)
 *   taskset -c 3 ./bench                                            (one chosen core)
 * It prints the three costs that host/sizing.md uses, and what they mean at 705.6 kHz.
 * The FFT is a plain textbook one: a good library (FFTW, PFFFT-double, vDSP) is several times faster. */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }
static void *mem(size_t n) { void *p = aligned_alloc(64, (n + 63) / 64 * 64); if (!p) { perror("memory"); exit(1); } return p; }
static volatile double sink;

/* 1. Direct filter: multiply-add two arrays, 16 separate sums. The vector type is GCC's and Clang's own; on a machine
 *    with narrower vector units (NEON: two doubles) the compiler splits it. */
typedef double v4 __attribute__((vector_size(32)));
static double dot(const double *a, const double *b, size_t n) {
    const v4 *x = (const v4 *)a, *y = (const v4 *)b;
    v4 s0 = {0}, s1 = {0}, s2 = {0}, s3 = {0};
    for (size_t i = 0; i + 4 <= n / 4; i += 4) {
        s0 += x[i] * y[i]; s1 += x[i + 1] * y[i + 1]; s2 += x[i + 2] * y[i + 2]; s3 += x[i + 3] * y[i + 3];
    }
    s0 += s1 + s2 + s3;
    return s0[0] + s0[1] + s0[2] + s0[3];
}
static double gmacs(size_t n) {
    double *a = mem(n * 8), *b = mem(n * 8), best = 1e9;
    for (size_t i = 0; i < n; i++) { a[i] = 1.0 / (i + 1); b[i] = 1e-3 * (i & 7); }
    int reps = (int)(1 + 100000000 / n);
    for (int k = 0; k < 5; k++) {
        double t = now();
        for (int r = 0; r < reps; r++) { a[r % n] += 1e-9; sink = dot(a, b, n); }
        t = (now() - t) / reps;
        if (t < best) best = t;
    }
    free(a); free(b);
    return n / best * 1e-9;
}

/* 2. Fifth-order noise shaper to 24 bits: each sample waits for the one before it, so vector units do not help. */
static double shaper_ns(void) {
    enum { N = 1 << 20 };
    double *x = mem(N * 8), best = 1e9;
    for (int i = 0; i < N; i++) x[i] = 0.25 * sin(i * 0.01);
    for (int k = 0; k < 5; k++) {
        double e1 = 0, e2 = 0, e3 = 0, e4 = 0, e5 = 0, sum = 0, t = now();
        for (int i = 0; i < N; i++) {
            double v = x[i] * 8388608.0 - (5 * e1 - 10 * e2 + 10 * e3 - 5 * e4 + e5);
            double y = (double)(int32_t)(v + (v < 0 ? -0.5 : 0.5));
            e5 = e4; e4 = e3; e3 = e2; e2 = e1; e1 = y - v;
            sum += y;
        }
        t = now() - t; sink = sum;
        if (t < best) best = t;
    }
    free(x);
    return best / N * 1e9;
}

/* 3. Complex FFT of 2^m points (Stockham, radix 2), the core of long-filter convolution. */
static void fft(int m, double *x, double *y, const double *w) {
    size_t n = (size_t)1 << m;
    for (size_t half = n / 2, s = 1; half >= 1; half /= 2, s *= 2) {
        for (size_t p = 0; p < half; p++) {
            double wr = w[2 * p * s], wi = w[2 * p * s + 1];
            const double *a = x + 2 * s * p, *b = x + 2 * s * (p + half);
            double *c = y + 4 * s * p, *d = c + 2 * s;
            for (size_t q = 0; q < 2 * s; q += 2) {
                double dr = a[q] - b[q], di = a[q + 1] - b[q + 1];
                c[q] = a[q] + b[q]; c[q + 1] = a[q + 1] + b[q + 1];
                d[q] = dr * wr - di * wi; d[q + 1] = dr * wi + di * wr;
            }
        }
        double *t = x; x = y; y = t;
    }
}
static double fft_ms(int m) {
    size_t n = (size_t)1 << m;
    double *x = mem(n * 16), *y = mem(n * 16), *w = mem(n * 8), best = 1e9;
    for (size_t i = 0; i < n / 2; i++) { w[2 * i] = cos(2 * M_PI * i / n); w[2 * i + 1] = -sin(2 * M_PI * i / n); }
    for (int k = 0; k < 3; k++) {
        for (size_t i = 0; i < 2 * n; i++) { x[i] = (double)(i % 101) / 101; y[i] = 0; }
        double t = now(); fft(m, x, y, w); t = now() - t; sink = x[1] + y[1];
        if (t < best) best = t;
    }
    free(x); free(y); free(w);
    return best * 1e3;
}

int main(void) {
    const double fs = 705600;
    double fast = gmacs(1 << 12), slow = gmacs(1 << 21), ns = shaper_ns(), ms = fft_ms(20);
    /* 2^20 taps, blocks of 2^21 real points = 2 complex transforms of 2^20, plus about a third for the rest. */
    double block = (1 << 20) / fs, longf = 2 * ms * 1.33e-3 / block;
    printf("direct filter, data in cache     %7.1f billion multiply-adds/s\n", fast);
    printf("direct filter, data in memory    %7.1f billion multiply-adds/s\n", slow);
    printf("noise shaper, 5th order          %7.1f ns per sample\n", ns);
    printf("FFT, 2^20 complex points         %7.1f ms\n\n", ms);
    printf("Share of this core for ONE channel at 705.6 kHz (real programs differ; keep half the core free):\n");
    printf("  filter of 200 multiply-adds per output sample   %6.2f %%\n", 200 * fs / (fast * 1e9) * 100);
    printf("  filter of 2^20 taps by FFT, 1.5 s blocks        %6.2f %%\n", longf * 100);
    printf("  noise shaper                                    %6.2f %%\n", ns * 1e-9 * fs * 100);
    return 0;
}
