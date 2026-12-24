/* SPDX-License-Identifier: MIT */
/* modsplit.c: the 7th-order 1-bit modulator of bench_kernels.c (error-feedback form, NTF = monic Butterworth
 * highpass with H_inf = 1.5), as a shared library for modsplit.py, in binary64 and in binary32 arithmetic,
 * with optional TPDF-free uniform dither, starting from zero state.
 * Build: gcc -O2 -shared -fPIC -ffp-contract=off -o modsplit.so modsplit.c -lm
 */
#include <math.h>
#include <stdint.h>

#define NSEC 4
static const double SOS[NSEC][4] = {
    {-1, 0, -0.83433764772127927, 0},
    {-2, 1, -1.6941671306887391, 0.72203039936096958},
    {-2, 1, -1.7699277079294824, 0.79903697959644926},
    {-2, 1, -1.892201937961562, 0.9233222035035481}};

static inline double urand(uint64_t *st) {
    uint64_t x = *st; x ^= x >> 12; x ^= x << 25; x ^= x >> 27; *st = x;
    return (double)((x * 2685821657736338717ULL) >> 11) * (1.0 / 9007199254740992.0) - 0.5;
}

/* returns max |v|; y gets +-1 */
double mod_d(const double *u, double *y, long n, double dith, uint64_t seed) {
    double z[NSEC][2] = {{0}}; double vm = 0; uint64_t st = seed | 1;
    for (long k = 0; k < n; k++) {
        double v = u[k] + z[0][0] + z[1][0] + z[2][0] + z[3][0];
        double q = v + (dith > 0 ? dith * urand(&st) : 0.0);
        double yy = q >= 0 ? 1.0 : -1.0, x = yy - v;
        if (fabs(v) > vm) vm = fabs(v);
        y[k] = yy;
        for (int s = 0; s < NSEC; s++) {
            double o = x + z[s][0];
            z[s][0] = SOS[s][0] * x - SOS[s][2] * o + z[s][1];
            z[s][1] = SOS[s][1] * x - SOS[s][3] * o;
            x = o;
        }
    }
    return vm;
}
double mod_f(const double *u, double *y, long n, double dith, uint64_t seed) {
    float z[NSEC][2] = {{0}}; float vm = 0; uint64_t st = seed | 1;
    float c[NSEC][4];
    for (int s = 0; s < NSEC; s++) for (int j = 0; j < 4; j++) c[s][j] = (float)SOS[s][j];
    for (long k = 0; k < n; k++) {
        float v = (float)u[k] + z[0][0] + z[1][0] + z[2][0] + z[3][0];
        float q = v + (dith > 0 ? (float)(dith * urand(&st)) : 0.0f);
        float yy = q >= 0 ? 1.0f : -1.0f, x = yy - v;
        if (fabsf(v) > vm) vm = fabsf(v);
        y[k] = yy;
        for (int s = 0; s < NSEC; s++) {
            float o = x + z[s][0];
            z[s][0] = c[s][0] * x - c[s][2] * o + z[s][1];
            z[s][1] = c[s][1] * x - c[s][3] * o;
            x = o;
        }
    }
    return vm;
}
