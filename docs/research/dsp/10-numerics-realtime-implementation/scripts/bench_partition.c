/* SPDX-License-Identifier: MIT */
/* bench_partition.c: re-measurement of the partition costs of bench_fft.c Part C, whose timed loop also generated its test
 * input (2B sin()/zero-fill steps per block), plus what bench_fft.c did not measure: spectral replication inside UPOLS (forward
 * FFT and delay line at the input rate), several channels at once, and the memory bandwidth behind the numbers.
 *
 * 2^20-tap x16 filter, 705.6 kHz out, binary64, FFTW 3.3.10 FFTW_MEASURE (5 s limit per plan).
 * Part A: complex multiply-accumulate Acc += X .* H streamed over arrays of growing size, 1/2/4 threads: GB/s read.
 * Part B: UPOLS, one channel; ns per output: plain (transform and delay line at the output rate) and replicated.
 * Part C: 1, 2, 4 channels at once, one thread each, P = 1 and 4 (replicated): ns per output per channel.
 * Build: gcc -O3 -march=x86-64-v3 -o bench_partition bench_partition.c -l:libfftw3.so.3 -lpthread -lm
 */
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
typedef double cpx[2];
typedef void *plan;
plan fftw_plan_dft_r2c_1d(int, double *, cpx *, unsigned);
plan fftw_plan_dft_c2r_1d(int, cpx *, double *, unsigned);
void fftw_execute(const plan); void fftw_destroy_plan(plan);
void *fftw_malloc(size_t); void fftw_free(void *); void fftw_set_timelimit(double);
#define FS 705600.0
#define N (1 << 20)
#define L 16
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }
static void mac(cpx *restrict Y, const cpx *restrict X, const cpx *restrict H, long n) {
    for (long k = 0; k < n; k++) { double a = X[k][0], b = X[k][1], c = H[k][0], d = H[k][1]; Y[k][0] += a * c - b * d; Y[k][1] += a * d + b * c; }
}
static void macr(cpx *restrict Y, const cpx *restrict Xend, const cpx *restrict H, long n) { /* X conjugated, running backwards */
    for (long k = 0; k < n; k++) { double a = Xend[-k][0], b = -Xend[-k][1], c = H[k][0], d = H[k][1]; Y[k][0] += a * c - b * d; Y[k][1] += a * d + b * c; }
}
typedef struct { int P, rep; double ns; pthread_barrier_t *bar; plan pf, pb; double *xi, *y; cpx *X, *Acc, *H, *FDL; int B, K, Ki, nx, nb; } job;
static void prep(job *j) {
    j->B = N / j->P; j->K = 2 * j->B; j->Ki = j->rep ? j->K / L : j->K; j->nx = j->Ki / 2 + 1; j->nb = j->B + 1;
    j->xi = fftw_malloc(8L * j->Ki); j->y = fftw_malloc(8L * j->K);
    j->X = fftw_malloc(16L * j->nx); j->Acc = fftw_malloc(16L * j->nb);
    j->H = fftw_malloc(16L * j->nb * j->P); j->FDL = fftw_malloc(16L * j->nx * j->P);
    j->pf = fftw_plan_dft_r2c_1d(j->Ki, j->xi, j->X, 0); j->pb = fftw_plan_dft_c2r_1d(j->K, j->Acc, j->y, 0);
    for (long i = 0; i < (long)j->nb * j->P; i++) { j->H[i][0] = 1e-3 * (i % 7); j->H[i][1] = 1e-3; }
    for (long i = 0; i < (long)j->nx * j->P; i++) { j->FDL[i][0] = 1e-3 * (i % 5); j->FDL[i][1] = -1e-3; }
}
static void *work(void *v) {
    job *j = v; int head = 0; double tot = 0, best = 1e30; long blocks = 0;
    int target = (int)fmax(6, (double)(1 << 22) / j->B);
    if (j->bar) pthread_barrier_wait(j->bar);
    for (int b = 0; b < target; b++) {
        for (int i = 0; i < j->Ki; i++) j->xi[i] = (j->rep || i % L == 0) ? ((i * 37 + b) % 101) * 0.01 - 0.5 : 0.0;  /* not timed */
        double t0 = now();
        fftw_execute(j->pf);
        head = (head + j->P - 1) % j->P;
        memcpy(j->FDL[(long)head * j->nx], j->X, 16L * j->nx);
        memset(j->Acc, 0, 16L * j->nb);
        for (int p = 0; p < j->P; p++) {
            const cpx *Xp = (const cpx *)j->FDL + (long)((head + p) % j->P) * j->nx, *Hp = (const cpx *)j->H + (long)p * j->nb;
            if (!j->rep) mac(j->Acc, Xp, Hp, j->nb);
            else for (long k = 0, h = j->Ki / 2; k < j->nb; k += 2 * h) {   /* bins k..k+h-1 = X[0..h-1]; k+h..k+2h-1 = conj X[h..1] */
                long n1 = j->nb - k < h ? j->nb - k : h, n2 = j->nb - k - h < h ? j->nb - k - h : h;
                mac(j->Acc + k, Xp, Hp + k, n1); if (n2 > 0) macr(j->Acc + k + h, Xp + h, Hp + k + h, n2);
            }
        }
        fftw_execute(j->pb);
        double dt = now() - t0; if (b) { tot += dt; blocks++; if (dt < best) best = dt; }
    }
    j->ns = (j->P <= 4 ? best : tot / blocks) / j->B * 1e9;
    return NULL;
}
static void done(job *j) { fftw_destroy_plan(j->pf); fftw_destroy_plan(j->pb); fftw_free(j->xi); fftw_free(j->y); fftw_free(j->X); fftw_free(j->Acc); fftw_free(j->H); fftw_free(j->FDL); }
static double runc(int P, int rep, int ch) {
    job j[4]; pthread_t t[4]; pthread_barrier_t bar; pthread_barrier_init(&bar, NULL, ch);
    for (int c = 0; c < ch; c++) { j[c].P = P; j[c].rep = rep; j[c].bar = &bar; prep(&j[c]); }
    for (int c = 0; c < ch; c++) pthread_create(&t[c], NULL, work, &j[c]);
    double m = 0; for (int c = 0; c < ch; c++) { pthread_join(t[c], NULL); if (j[c].ns > m) m = j[c].ns; }
    for (int c = 0; c < ch; c++) done(&j[c]);
    return m;
}
typedef struct { long n; double gbs; pthread_barrier_t *bar; } sj;
static void *stream(void *v) {
    sj *s = v; long nb = 4096, m = s->n / nb; cpx *H = fftw_malloc(16 * s->n), *X = fftw_malloc(16 * s->n), *Y = fftw_malloc(16 * nb);
    for (long i = 0; i < s->n; i++) { H[i][0] = H[i][1] = 1e-3; X[i][0] = X[i][1] = 1e-3; }
    memset(Y, 0, 16 * nb); int reps = (int)fmax(4, 3e7 / s->n); double best = 1e30;
    pthread_barrier_wait(s->bar);
    for (int q = 0; q < 6; q++) { double t0 = now(); for (int r = 0; r < reps; r++) for (long i = 0; i < m; i++) mac(Y, X + i * nb, H + i * nb, nb); double t = (now() - t0) / reps; if (t < best) best = t; }
    s->gbs = 32.0 * s->n / best * 1e-9; volatile double z = Y[0][0]; (void)z;
    fftw_free(H); fftw_free(X); fftw_free(Y); return NULL;
}
int main(void) {
    fftw_set_timelimit(5.0);
    printf("# bench_partition.c: 2^20 taps x16, binary64, 705.6 kHz; ns per output sample (x real time)\n## Part A: spectral MAC streaming rate, GB/s read (sum over threads)\n");
    for (int th = 1; th <= 4; th *= 2) {
        printf("%d thread(s):", th);
        for (long mb = 1; mb <= 64; mb *= 4) {
            sj s[4]; pthread_t t[4]; pthread_barrier_t bar; pthread_barrier_init(&bar, NULL, th); double g = 0;
            for (int c = 0; c < th; c++) { s[c].n = mb * 1048576 / 32; s[c].bar = &bar; pthread_create(&t[c], NULL, stream, &s[c]); }
            for (int c = 0; c < th; c++) { pthread_join(t[c], NULL); g += s[c].gbs; }
            printf("  %ld MB/thread %.1f", mb, g);
        }
        printf("\n"); fflush(stdout);
    }
    printf("## Part B: UPOLS, one channel, one thread\n%6s %9s %10s %18s %18s\n", "P", "B", "latency", "plain", "replicated");
    for (int P = 1; P <= 1024; P *= 4) {
        double a = runc(P, 0, 1), b = runc(P, 1, 1);
        printf("%6d %9d %7.2f ms %8.1f (%5.1fx) %9.1f (%5.1fx)\n", P, N / P, N / P / FS * 1e3, a, 1e9 / (a * FS), b, 1e9 / (b * FS)); fflush(stdout);
    }
    printf("## Part C: channels at once, one thread each, replicated: ns per output of the slowest channel\n");
    for (int P = 1; P <= 256; P *= (P == 4 ? 64 : 4)) { printf("P = %3d:", P); for (int ch = 1; ch <= 4; ch *= 2) printf("  %d ch %.1f", ch, runc(P, 1, ch)); printf("\n"); fflush(stdout); }
    return 0;
}
