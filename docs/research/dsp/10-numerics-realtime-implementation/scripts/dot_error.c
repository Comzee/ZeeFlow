/* SPDX-License-Identifier: MIT */
/* dot_error.c: rounding error of one long FIR dot product (one polyphase branch of a windowed-sinc
 * interpolator) under different summation methods and precisions, against a binary128 reference.
 *
 * Build:  gcc -O2 -march=x86-64 -mfma -ffp-contract=off -fno-fast-math -o dot_error dot_error.c -lm
 *   (-ffp-contract=off so that plain a*b+c is never fused; the FMA variants call fma() explicitly;
 *    -march=x86-64 + -mfma lets fma() compile to vfmadd without letting the compiler vectorise reductions,
 *    which it may not do anyway without -ffast-math.)
 * Run:    ./dot_error > dot_error.out      (about 1 minute, < 100 MB)
 *
 * Taps: phase p = L/2 of a length-(L*N) Kaiser-windowed sinc interpolator with L = 16, beta = 20, i.e.
 *   h[k] = sinc(k - N/2 + 1/2) * w(k)  (a half-sample-offset sinc, the phase with the largest sum |h|).
 * Data: four kinds, each scaled so full scale = 1.0:
 *   white  : uniform in [-1, 1)
 *   sine   : 0.999 * sin(2 pi 997/44100 n + phi)
 *   dc     : 1.0 (all data equal: the case where rounding errors are not independent)
 *   low    : white at -120 dBFS (floating point error is relative, so it scales with the signal)
 * M = 64 outputs per (N, data) cell: the data window is shifted by one sample per output.
 * Reference: products formed exactly in binary128 (53+53 = 106 <= 113 bits) and summed in binary128.
 * Error is reported in dB re full scale (1.0): rms over the 64 outputs and max.
 */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef __float128 q;

static double bessel_i0(double x) { /* power series, enough terms for x <= 40 */
    long double s = 1, t = 1, y = (long double)x * x / 4;
    for (int k = 1; k < 500; k++) { t *= y / ((long double)k * k); s += t; if (t < 1e-25L * s) break; }
    return (double)s;
}

/* splitmix64 for reproducible data */
static unsigned long long sm_state = 0x9E3779B97F4A7C15ULL;
static unsigned long long sm64(void) {
    unsigned long long z = (sm_state += 0x9E3779B97F4A7C15ULL);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL; z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}
static double urand(void) { return (double)(sm64() >> 11) * 0x1.0p-53 * 2.0 - 1.0; }

/* ---- summation methods on double data ---- */
static double d_naive(const double *h, const double *x, long n) {
    double s = 0; for (long i = 0; i < n; i++) s += h[i] * x[i]; return s;
}
static double d_naive_fma(const double *h, const double *x, long n) {
    double s = 0; for (long i = 0; i < n; i++) s = fma(h[i], x[i], s); return s;
}
/* outside-in: alternate the two tails, centre last (small terms first for a sinc) */
static double d_outside_in(const double *h, const double *x, long n) {
    double s = 0; long a = 0, b = n - 1;
    while (a <= b) { s += h[a] * x[a]; a++; if (a <= b) { s += h[b] * x[b]; b--; } }
    return s;
}
/* L independent accumulators (what a SIMD loop with L lanes does), lanes added pairwise at the end */
static double d_lanes(const double *h, const double *x, long n, int L) {
    double acc[64] = {0};
    long i = 0;
    for (; i + L <= n; i += L) for (int j = 0; j < L; j++) acc[j] += h[i + j] * x[i + j];
    for (; i < n; i++) acc[0] += h[i] * x[i];
    for (int w = L; w > 1; w /= 2) for (int j = 0; j < w / 2; j++) acc[j] += acc[j + w / 2];
    return acc[0];
}
static double d_pairwise_rec(const double *p, long n) {
    if (n <= 8) { double s = 0; for (long i = 0; i < n; i++) s += p[i]; return s; }
    long m = n / 2; return d_pairwise_rec(p, m) + d_pairwise_rec(p + m, n - m);
}
static double d_kahan(const double *h, const double *x, long n) {
    double s = 0, c = 0;
    for (long i = 0; i < n; i++) { double y = h[i] * x[i] - c; double t = s + y; c = (t - s) - y; s = t; }
    return s;
}
static double d_neumaier(const double *h, const double *x, long n) {
    double s = 0, c = 0;
    for (long i = 0; i < n; i++) {
        double p = h[i] * x[i], t = s + p;
        if (fabs(s) >= fabs(p)) c += (s - t) + p; else c += (p - t) + s;
        s = t;
    }
    return s + c;
}
/* Ogita-Rump-Oishi Dot2 with TwoProductFMA: result as if computed in doubled precision */
static double d_dot2(const double *h, const double *x, long n) {
    double p = h[0] * x[0], s = fma(h[0], x[0], -p);
    for (long i = 1; i < n; i++) {
        double hh = h[i] * x[i], r = fma(h[i], x[i], -hh);
        double pn = p + hh, z = pn - p, qq = (p - (pn - z)) + (hh - z);
        p = pn; s = s + (qq + r);
    }
    return p + s;
}
static double ld_naive(const double *h, const double *x, long n) {
    long double s = 0; for (long i = 0; i < n; i++) s += (long double)h[i] * x[i]; return (double)s;
}
/* ---- float variants: taps and data rounded to binary32 first ---- */
static double f_naive(const float *h, const float *x, long n) {
    float s = 0; for (long i = 0; i < n; i++) s += h[i] * x[i]; return s;
}
static double f_lanes(const float *h, const float *x, long n, int L) {
    float acc[64] = {0}; long i = 0;
    for (; i + L <= n; i += L) for (int j = 0; j < L; j++) acc[j] += h[i + j] * x[i + j];
    for (; i < n; i++) acc[0] += h[i] * x[i];
    for (int w = L; w > 1; w /= 2) for (int j = 0; j < w / 2; j++) acc[j] += acc[j + w / 2];
    return acc[0];
}
static float f_pairwise_rec(const float *p, long n) {
    if (n <= 8) { float s = 0; for (long i = 0; i < n; i++) s += p[i]; return s; }
    long m = n / 2; return f_pairwise_rec(p, m) + f_pairwise_rec(p + m, n - m);
}
static double f_dacc(const float *h, const float *x, long n) { /* float data, double accumulator */
    double s = 0; for (long i = 0; i < n; i++) s += (double)h[i] * x[i]; return s;
}
static double f_kahan(const float *h, const float *x, long n) {
    float s = 0, c = 0;
    for (long i = 0; i < n; i++) { float y = h[i] * x[i] - c; float t = s + y; c = (t - s) - y; s = t; }
    return s;
}

#define NMETH 15
static const char *mname[NMETH] = {
    "f64 naive (index order)", "f64 naive FMA", "f64 outside-in", "f64 4 lanes", "f64 8 lanes",
    "f64 pairwise", "f64 Kahan", "f64 Neumaier", "f64 Dot2 (ORO, FMA)", "x87 80-bit naive",
    "f32 naive", "f32 16 lanes", "f32 pairwise", "f32 Kahan", "f32 data, f64 acc"};

int main(void) {
    const int L = 16, M = 64;
    const double beta = 20.0;
    const char *dname[4] = {"white", "sine", "dc", "low"};
    printf("# dot_error.c: error of one FIR dot product, dB re full scale (1.0); rms / max over %d outputs\n", M);
    printf("# taps: phase L/2 of a Kaiser(beta=%.0f) windowed-sinc interpolator, L=%d, N taps per phase\n", beta, L);
    printf("# f32 rows: error against the exact result for the ORIGINAL double taps and data (includes rounding of the\n");
    printf("#   inputs to binary32); the 'f32 inputs only' row is that representation error alone (exact arithmetic).\n");
    for (int lg = 10; lg <= 20; lg += 2) {
        long N = 1L << lg;
        double *h = malloc(N * sizeof *h), *pr = malloc(N * sizeof *pr);
        float *hf = malloc(N * sizeof *hf), *prf = malloc(N * sizeof *prf);
        double *xall = malloc((N + M) * sizeof *xall);
        float *xf = malloc((N + M) * sizeof *xf);
        double sumabs = 0, i0b = bessel_i0(beta);
        long Ltot = (long)L * N;
        for (long k = 0; k < N; k++) {
            long idx = k * L + L / 2;                           /* index in the full filter */
            double t = (double)(idx - Ltot / 2) / L;           /* = k - N/2 + 1/2 */
            double r = 2.0 * idx / (Ltot - 1) - 1.0;
            double w = bessel_i0(beta * sqrt(fmax(0.0, 1 - r * r))) / i0b;
            h[k] = sin(M_PI * t) / (M_PI * t) * w;
            hf[k] = (float)h[k]; sumabs += fabs(h[k]);
        }
        printf("\n## N = %ld taps (2^%d), sum|h| = %.3f\n", N, lg, sumabs);
        printf("%-26s", "method");
        for (int d = 0; d < 4; d++) printf(" | %-17s", dname[d]);
        printf("\n");
        double res[NMETH + 1][4][2];
        for (int d = 0; d < 4; d++) {
            sm_state = 12345 + lg;
            double phi = 0.3;
            for (long i = 0; i < N + M; i++) {
                double v;
                if (d == 0) v = urand();
                else if (d == 1) v = 0.999 * sin(2 * M_PI * 997.0 / 44100.0 * i + phi);
                else if (d == 2) v = 1.0;
                else v = 1e-6 * urand();
                xall[i] = v; xf[i] = (float)v;
            }
            double se[NMETH + 1] = {0}, mx[NMETH + 1] = {0};
            for (int m = 0; m < M; m++) {
                const double *x = xall + m; const float *xff = xf + m;
                q ref = 0, reff = 0;
                for (long i = 0; i < N; i++) { ref += (q)h[i] * (q)x[i]; reff += (q)hf[i] * (q)xff[i]; }
                for (long i = 0; i < N; i++) { pr[i] = h[i] * x[i]; prf[i] = hf[i] * xff[i]; }
                double y[NMETH + 1];
                y[0] = d_naive(h, x, N); y[1] = d_naive_fma(h, x, N); y[2] = d_outside_in(h, x, N);
                y[3] = d_lanes(h, x, N, 4); y[4] = d_lanes(h, x, N, 8); y[5] = d_pairwise_rec(pr, N);
                y[6] = d_kahan(h, x, N); y[7] = d_neumaier(h, x, N); y[8] = d_dot2(h, x, N);
                y[9] = ld_naive(h, x, N);
                y[10] = f_naive(hf, xff, N); y[11] = f_lanes(hf, xff, N, 16); y[12] = f_pairwise_rec(prf, N);
                y[13] = f_kahan(hf, xff, N); y[14] = f_dacc(hf, xff, N);
                y[15] = (double)reff; /* f32 inputs, exact arithmetic */
                for (int k = 0; k <= NMETH; k++) {
                    double e = (double)((q)y[k] - ref);
                    se[k] += e * e; if (fabs(e) > mx[k]) mx[k] = fabs(e);
                }
            }
            for (int k = 0; k <= NMETH; k++) { res[k][d][0] = sqrt(se[k] / M); res[k][d][1] = mx[k]; }
        }
        for (int k = 0; k <= NMETH; k++) {
            printf("%-26s", k < NMETH ? mname[k] : "f32 inputs only (exact)");
            for (int d = 0; d < 4; d++) {
                double r = res[k][d][0], m = res[k][d][1];
                if (r == 0) printf(" |   exact   /  exact");
                else printf(" | %7.1f / %7.1f", 20 * log10(r), 20 * log10(m));
            }
            printf("\n");
        }
        fflush(stdout);
        free(h); free(pr); free(hf); free(prf); free(xall); free(xf);
    }
    return 0;
}
