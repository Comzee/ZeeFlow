/* SPDX-License-Identifier: MIT */
/* timesplit.c: helper of timesplit.py. A 1-bit modulator of order m as a chain of delaying integrators (CIFF, STF = 1) whose
 * states are exact 64-bit integers (units of 2^-F), so that two runs can be compared, and merge, exactly:
 *     v = u + sum a_i x_i (binary64);  y = sign(v + dither) = +-1;  x_1 += u - y;  x_i += x_{i-1} (old value)
 * Build: gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o timesplit.so timesplit.c -lm
 */
#include <math.h>
#include <stdint.h>
#include <string.h>
#define MM 9
static inline double dith(uint64_t k, double amp) { /* counter-based, so every run sees the same dither at sample k */
    uint64_t z = k * 0x9E3779B97F4A7C15ull + 0x1234567ull; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull; z = (z ^ (z >> 27)) * 0x94D049BB133111EBull; z ^= z >> 31;
    return amp * ((double)(z >> 11) * 0x1p-53 - 0.5);
}
static inline int step(int64_t u, int64_t *x, const double *a, int m, int F, double d) {
    double s = ldexp(1.0, -F), v = u * s; for (int i = 0; i < m; i++) v += a[i] * (x[i] * s);
    int y = v + d >= 0 ? 1 : -1;
    for (int i = m - 1; i > 0; i--) x[i] += x[i - 1];
    x[0] += u - ((int64_t)y << F);
    return y;
}
/* returns the largest |x_m| seen (overflow check), runs samples k0 .. k0+n-1 of u */
double run(const int64_t *u, signed char *y, long k0, long n, int64_t *x, const double *a, int m, int F, double amp) {
    double mx = 0;
    for (long k = k0; k < k0 + n; k++) { int q = step(u[k], x, a, m, F, amp ? dith(k, amp) : 0); if (y) y[k] = q; double t = fabs((double)x[m - 1]); if (t > mx) mx = t; }
    return ldexp(mx, -F);
}
/* residues: x_i(k) modulo 2 are fixed by the input alone: r_1 += u + 1, r_i += r_{i-1} (mod 2, here mod 2^64 units) */
void residues(const int64_t *u, long k0, long n, uint64_t *r, int m, int F) {
    for (long k = k0; k < k0 + n; k++) { for (int i = m - 1; i > 0; i--) r[i] += r[i - 1]; r[0] += (uint64_t)u[k] + ((uint64_t)1 << F); }
}
/* A (state xa) and B (state xb) run side by side over samples k0 .. k0+n-1; the splice point k (B used from k on) minimises
 * |R d|^2, d = xa(k) - xb(k). ya, yb get the bits (index 0 = k0). At return xa, xb are the end states. Returns k - k0; *best the
 * value, *merged the first k - k0 where the states are identical (-1 if never). */
long overlap(const int64_t *u, long k0, long n, int64_t *xa, int64_t *xb, const double *a, int m, int F, double amp, const double *R,
             signed char *ya, signed char *yb, double *best, long *merged) {
    double b = 1e300; long kb = 0; *merged = -1;
    for (long k = 0; k <= n; k++) {
        double d[MM], q = 0; int same = 1;
        for (int i = 0; i < m; i++) { int64_t t = xa[i] - xb[i]; same &= t == 0; d[i] = ldexp((double)t, -F); }
        if (same && *merged < 0) *merged = k;
        for (int i = 0; i < m; i++) { double s = 0; for (int j = i; j < m; j++) s += R[i * m + j] * d[j]; q += s * s; }
        if (q < b) { b = q; kb = k; }
        if (k == n) break;
        double dd = amp ? dith(k0 + k, amp) : 0;
        ya[k] = step(u[k0 + k], xa, a, m, F, dd); yb[k] = step(u[k0 + k], xb, a, m, F, dd);
    }
    *best = b; return kb;
}
