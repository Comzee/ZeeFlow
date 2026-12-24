/* SPDX-License-Identifier: MIT */
/* bench_fft.c: FFTW 3.3.10 throughput on this machine, and the cost of applying a 2^20-tap x16 interpolation
 * filter by FFT convolution (one-block overlap-save, spectral-replication overlap-save, uniformly partitioned).
 *
 * Build (the distribution ships the FFTW shared libraries but not the header, so the few prototypes are declared
 * here):
 *   gcc -O2 -march=x86-64-v3 -o bench_fft bench_fft.c -l:libfftw3.so.3 -l:libfftw3f.so.3 \
 *       -l:libfftw3_threads.so.3 -l:libfftw3f_threads.so.3 -lm
 * Run:  ./bench_fft > bench_fft.out          (a few minutes; peak memory about 1.3 GB at 2^24)
 *
 * Everything is single-channel; a stereo stream costs twice. "x RT" is how many times faster than real time one
 * channel of 44.1 kHz input upsampled to 705.6 kHz is processed (higher is better).
 */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef double fftw_complex[2];
typedef float fftwf_complex[2];
typedef void *fftw_plan;
typedef void *fftwf_plan;
fftw_plan fftw_plan_dft_r2c_1d(int n, double *in, fftw_complex *out, unsigned flags);
fftw_plan fftw_plan_dft_c2r_1d(int n, fftw_complex *in, double *out, unsigned flags);
void fftw_execute(const fftw_plan p);
void fftw_destroy_plan(fftw_plan p);
void *fftw_malloc(size_t n);
void fftw_free(void *p);
int fftw_init_threads(void);
void fftw_plan_with_nthreads(int n);
void fftw_set_timelimit(double t);
fftwf_plan fftwf_plan_dft_r2c_1d(int n, float *in, fftwf_complex *out, unsigned flags);
fftwf_plan fftwf_plan_dft_c2r_1d(int n, fftwf_complex *in, float *out, unsigned flags);
void fftwf_execute(const fftwf_plan p);
void fftwf_destroy_plan(fftwf_plan p);
void *fftwf_malloc(size_t n);
void fftwf_free(void *p);
int fftwf_init_threads(void);
void fftwf_plan_with_nthreads(int n);
void fftwf_set_timelimit(double t);
#define FFTW_MEASURE 0U
#define FFTW_ESTIMATE (1U << 6)

static double now(void) {
    struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec;
}

/* time (seconds) of one r2c + one c2r pair of size n, best of several runs lasting >= 0.3 s in total */
static double time_pair_d(int n, int threads, unsigned flags) {
    fftw_plan_with_nthreads(threads);
    double *x = fftw_malloc(sizeof(double) * n);
    fftw_complex *X = fftw_malloc(sizeof(fftw_complex) * (n / 2 + 1));
    fftw_plan pf = fftw_plan_dft_r2c_1d(n, x, X, flags), pb = fftw_plan_dft_c2r_1d(n, X, x, flags);
    for (int i = 0; i < n; i++) x[i] = sin(0.001 * i);
    double best = 1e30, tot = 0; int reps = 0;
    while (tot < 0.3 || reps < 3) {
        double t0 = now(); fftw_execute(pf); fftw_execute(pb); double dt = now() - t0;
        for (int i = 0; i < n; i++) x[i] *= 1.0 / n;
        if (dt < best) best = dt; tot += dt; reps++;
    }
    fftw_destroy_plan(pf); fftw_destroy_plan(pb); fftw_free(x); fftw_free(X);
    return best;
}
static double time_pair_f(int n, int threads, unsigned flags) {
    fftwf_plan_with_nthreads(threads);
    float *x = fftwf_malloc(sizeof(float) * n);
    fftwf_complex *X = fftwf_malloc(sizeof(fftwf_complex) * (n / 2 + 1));
    fftwf_plan pf = fftwf_plan_dft_r2c_1d(n, x, X, flags), pb = fftwf_plan_dft_c2r_1d(n, X, x, flags);
    for (int i = 0; i < n; i++) x[i] = sinf(0.001f * i);
    double best = 1e30, tot = 0; int reps = 0;
    while (tot < 0.3 || reps < 3) {
        double t0 = now(); fftwf_execute(pf); fftwf_execute(pb); double dt = now() - t0;
        for (int i = 0; i < n; i++) x[i] *= 1.0f / n;
        if (dt < best) best = dt; tot += dt; reps++;
    }
    fftwf_destroy_plan(pf); fftwf_destroy_plan(pb); fftwf_free(x); fftwf_free(X);
    return best;
}

/* complex multiply of n bins: Y = X .* H */
static void cmul(fftw_complex *Y, const fftw_complex *X, const fftw_complex *H, int n) {
    for (int k = 0; k < n; k++) {
        double a = X[k][0], b = X[k][1], c = H[k][0], d = H[k][1];
        Y[k][0] = a * c - b * d; Y[k][1] = a * d + b * c;
    }
}
static void cmulf(fftwf_complex *Y, const fftwf_complex *X, const fftwf_complex *H, int n) {
    for (int k = 0; k < n; k++) {
        float a = X[k][0], b = X[k][1], c = H[k][0], d = H[k][1];
        Y[k][0] = a * c - b * d; Y[k][1] = a * d + b * c;
    }
}

/* Overlap-save at the output rate: block of K samples (zero-stuffed input), B = K - N + 1 new outputs.
 * Returns seconds per output sample (best of 3 blocks after a warm-up). */
static double ols_output_rate_d(int K, int N, int threads) {
    fftw_plan_with_nthreads(threads);
    double *x = fftw_malloc(sizeof(double) * K);
    fftw_complex *X = fftw_malloc(sizeof(fftw_complex) * (K / 2 + 1)), *H = fftw_malloc(sizeof(fftw_complex) * (K / 2 + 1));
    fftw_plan pf = fftw_plan_dft_r2c_1d(K, x, X, FFTW_MEASURE), pb = fftw_plan_dft_c2r_1d(K, X, x, FFTW_MEASURE);
    for (int k = 0; k <= K / 2; k++) { H[k][0] = 1.0 / K; H[k][1] = 0; }
    double best = 1e30;
    for (int r = 0; r < 4; r++) {
        for (int i = 0; i < K; i++) x[i] = (i % 16 == 0) ? sin(0.37 * i) : 0.0;  /* zero-stuffed block */
        double t0 = now(); fftw_execute(pf); cmul(X, X, H, K / 2 + 1); fftw_execute(pb); double dt = now() - t0;
        if (r && dt < best) best = dt;
    }
    fftw_destroy_plan(pf); fftw_destroy_plan(pb); fftw_free(x); fftw_free(X); fftw_free(H);
    return best / (K - N + 1);
}
static double ols_output_rate_f(int K, int N, int threads) {
    fftwf_plan_with_nthreads(threads);
    float *x = fftwf_malloc(sizeof(float) * K);
    fftwf_complex *X = fftwf_malloc(sizeof(fftwf_complex) * (K / 2 + 1)), *H = fftwf_malloc(sizeof(fftwf_complex) * (K / 2 + 1));
    fftwf_plan pf = fftwf_plan_dft_r2c_1d(K, x, X, FFTW_MEASURE), pb = fftwf_plan_dft_c2r_1d(K, X, x, FFTW_MEASURE);
    for (int k = 0; k <= K / 2; k++) { H[k][0] = 1.0f / K; H[k][1] = 0; }
    double best = 1e30;
    for (int r = 0; r < 4; r++) {
        for (int i = 0; i < K; i++) x[i] = (i % 16 == 0) ? sinf(0.37f * i) : 0.0f;
        double t0 = now(); fftwf_execute(pf); cmulf(X, X, H, K / 2 + 1); fftwf_execute(pb); double dt = now() - t0;
        if (r && dt < best) best = dt;
    }
    fftwf_destroy_plan(pf); fftwf_destroy_plan(pb); fftwf_free(x); fftwf_free(X); fftwf_free(H);
    return best / (K - N + 1);
}

/* Spectral replication: input block of K/L samples at the input rate, forward FFT of size K/L, the K/2+1 bins of
 * the zero-stuffed block are the L-fold periodic repetition of those K/(2L)+1 bins (conjugate-mirrored), multiply
 * by H, inverse FFT of size K. */
static double ols_replication_d(int K, int N, int L, int threads) {
    fftw_plan_with_nthreads(threads);
    int Ki = K / L;
    double *xi = fftw_malloc(sizeof(double) * Ki), *y = fftw_malloc(sizeof(double) * K);
    fftw_complex *Xi = fftw_malloc(sizeof(fftw_complex) * (Ki / 2 + 1));
    fftw_complex *Y = fftw_malloc(sizeof(fftw_complex) * (K / 2 + 1)), *H = fftw_malloc(sizeof(fftw_complex) * (K / 2 + 1));
    fftw_plan pf = fftw_plan_dft_r2c_1d(Ki, xi, Xi, FFTW_MEASURE), pb = fftw_plan_dft_c2r_1d(K, Y, y, FFTW_MEASURE);
    for (int k = 0; k <= K / 2; k++) { H[k][0] = 1.0 / K; H[k][1] = 0; }
    double best = 1e30;
    for (int r = 0; r < 4; r++) {
        for (int i = 0; i < Ki; i++) xi[i] = sin(0.37 * i);
        double t0 = now();
        fftw_execute(pf);
        for (int k = 0; k <= K / 2; k++) {
            int m = k % Ki;                         /* bin of the input-rate DFT, period Ki */
            double re, im;
            if (m <= Ki / 2) { re = Xi[m][0]; im = Xi[m][1]; } else { re = Xi[Ki - m][0]; im = -Xi[Ki - m][1]; }
            double c = H[k][0], d = H[k][1];
            Y[k][0] = re * c - im * d; Y[k][1] = re * d + im * c;
        }
        fftw_execute(pb);
        double dt = now() - t0;
        if (r && dt < best) best = dt;
    }
    fftw_destroy_plan(pf); fftw_destroy_plan(pb); fftw_free(xi); fftw_free(y); fftw_free(Xi); fftw_free(Y); fftw_free(H);
    return best / (K - N + 1);
}

/* Uniformly partitioned overlap-save (UPOLS) at the output rate, P partitions of B = N/P taps, FFT size 2B,
 * frequency-domain delay line of P spectra. Seconds per output sample, averaged over enough blocks. */
static double upols_d(int N, int P) {
    fftw_plan_with_nthreads(1);
    int B = N / P, K = 2 * B, nb = B + 1;
    double *x = fftw_malloc(sizeof(double) * K);
    fftw_complex *X = fftw_malloc(sizeof(fftw_complex) * nb), *Acc = fftw_malloc(sizeof(fftw_complex) * nb);
    fftw_complex *H = fftw_malloc(sizeof(fftw_complex) * (size_t)nb * P), *FDL = fftw_malloc(sizeof(fftw_complex) * (size_t)nb * P);
    fftw_plan pf = fftw_plan_dft_r2c_1d(K, x, X, FFTW_MEASURE), pb = fftw_plan_dft_c2r_1d(K, Acc, x, FFTW_MEASURE);
    for (size_t i = 0; i < (size_t)nb * P; i++) { H[i][0] = 1e-3 * (i % 7); H[i][1] = 1e-3; FDL[i][0] = FDL[i][1] = 0; }
    int head = 0;
    long blocks = 0; double t0 = 0, t;
    int warm = P < 8 ? 2 : P;  /* fill the delay line once before timing */
    long target = warm + (long)fmax(8, (double)(1 << 22) / B);  /* time at least ~4M outputs */
    for (long b = 0; b < target; b++) {
        if (b == warm) t0 = now();
        for (int i = 0; i < K; i++) x[i] = (i % 16 == 0) ? sin(0.37 * (i + b)) : 0.0;
        fftw_execute(pf);
        head = (head + P - 1) % P;
        memcpy(FDL[(size_t)head * nb], X, sizeof(fftw_complex) * nb);
        memset(Acc, 0, sizeof(fftw_complex) * nb);
        for (int p = 0; p < P; p++) {
            const fftw_complex *Xp = FDL + (size_t)((head + p) % P) * nb, *Hp = H + (size_t)p * nb;
            for (int k = 0; k < nb; k++) {
                double a = Xp[k][0], bb = Xp[k][1], c = Hp[k][0], d = Hp[k][1];
                Acc[k][0] += a * c - bb * d; Acc[k][1] += a * d + bb * c;
            }
        }
        fftw_execute(pb);
        if (b >= warm) blocks++;
    }
    t = now() - t0;
    fftw_destroy_plan(pf); fftw_destroy_plan(pb); fftw_free(x); fftw_free(X); fftw_free(Acc); fftw_free(H); fftw_free(FDL);
    return t / ((double)blocks * B);
}

int main(int argc, char **argv) {
    fftw_init_threads(); fftwf_init_threads();
    fftw_set_timelimit(20.0); fftwf_set_timelimit(20.0);
    const double fs_out = 705600.0;
    printf("# bench_fft.c on this machine; FFTW 3.3.10 (Ubuntu build), FFTW_MEASURE plans\n");
    printf("# Part A: one r2c + one c2r of size n. 'flop rate' = 2 x 2.5 n log2 n / time (the usual FFT metric)\n");
    printf("%-6s | %-26s | %-26s | %-26s\n", "log2 n", "f64 1 thread: us, GF/s", "f64 2 threads: us, GF/s", "f32 1 thread: us, GF/s");
    for (int lg = 10; lg <= 24; lg++) {
        int n = 1 << lg;
        double fl = 2 * 2.5 * n * lg;
        double t1 = time_pair_d(n, 1, FFTW_MEASURE);
        double t2 = lg >= 14 ? time_pair_d(n, 2, FFTW_MEASURE) : NAN;
        double tf = time_pair_f(n, 1, FFTW_MEASURE);
        printf("%-6d | %12.1f %8.2f     | %12.1f %8.2f     | %12.1f %8.2f\n", lg, t1 * 1e6, fl / t1 * 1e-9,
               t2 * 1e6, fl / t2 * 1e-9, tf * 1e6, fl / tf * 1e-9);
        fflush(stdout);
    }
    printf("\n# Part B: 2^20-tap x16 filter (705.6 kHz out), one channel. ns per output sample and x real time\n");
    int N = 1 << 20;
    for (int lg = 21; lg <= 23; lg++) {
        int K = 1 << lg;
        double a = ols_output_rate_d(K, N, 1), a2 = ols_output_rate_d(K, N, 2), f = ols_output_rate_f(K, N, 1);
        double r = ols_replication_d(K, N, 16, 1);
        printf("K=2^%d (B=%d, block %.0f ms): OLS f64 1t %.2f ns (%.0fx RT) | f64 2t %.2f ns (%.0fx) | f32 1t %.2f ns (%.0fx) | replication f64 1t %.2f ns (%.0fx)\n",
               lg, K - N + 1, (K - N + 1) / fs_out * 1e3, a * 1e9, 1 / (a * fs_out), a2 * 1e9, 1 / (a2 * fs_out),
               f * 1e9, 1 / (f * fs_out), r * 1e9, 1 / (r * fs_out));
        fflush(stdout);
    }
    printf("\n# Part C: uniformly partitioned OLS of the same 2^20 taps, f64, 1 thread, P partitions of B = N/P,\n");
    printf("#   FFT size 2B; block latency B / 705.6 kHz; filter + delay-line spectra streamed per block = 2*P*(B+1)*16 bytes\n");
    for (int P = 1; P <= 1024; P *= 4) {
        int B = N / P;
        double s = upols_d(N, P);
        double bytes = 2.0 * P * (B + 1) * 16 / B;  /* bytes streamed per output sample */
        printf("P=%5d B=%8d latency %8.2f ms: %8.2f ns/output (%6.1fx RT), %7.1f bytes/output -> %6.2f GB/s at real time\n",
               P, B, B / fs_out * 1e3, s * 1e9, 1 / (s * fs_out), bytes, bytes * fs_out * 1e-9);
        fflush(stdout);
    }
    return 0;
}
