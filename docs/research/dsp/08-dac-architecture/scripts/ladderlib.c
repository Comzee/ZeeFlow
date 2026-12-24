/* SPDX-License-Identifier: MIT */
/* Sample loops for the word-length and known-level experiments (compiled on first use by ladderlib.py).
   v = round(x + d + error feedback); the fed-back output is the word itself (naive) or the ladder's real level (known). */
#include <math.h>
#include <string.h>
static double level(long u, const double *w, int nb, int kind, long half) {
    double s = 0; int k;
    if (kind == 0) { for (k = 0; k < nb; k++) if ((u >> k) & 1) s += w[k]; return s - half; }
    long c = u - half, m = c < 0 ? -c : c; const double *p = c < 0 ? w + nb : w;      /* sign-magnitude: two tables */
    for (k = 0; k < nb; k++) if ((m >> k) & 1) s += p[k];
    return c < 0 ? -s : s;
}
/* (1-z^-1)^order error feedback.  lsb = output word step in 24-bit LSB; x,y in 24-bit LSB */
void shape(const double *x, const double *d, long n, int order, double lsb, const double *w, int nb, int kind, double *y) {
    double h[16], cf[16]; int k; long i, half = 1L << (nb - 1);
    memset(h, 0, sizeof h);
    double b = 1; for (k = 1; k <= order; k++) { b = b * (order - k + 1) / k; cf[k] = (k % 2) ? -b : b; }
    for (i = 0; i < n; i++) {
        double a = 0, v, q, r;
        for (k = 1; k <= order; k++) a += cf[k] * h[k];
        v = x[i] / lsb + a; q = floor(v + d[i] + 0.5) * lsb;
        if (q > half - 1) q = half - 1; if (q < -half) q = -half;
        y[i] = q; r = w ? level((long)q + half, w, nb, kind, half) : q;
        for (k = order; k > 1; k--) h[k] = h[k - 1];
        if (order) h[1] = r / lsb - v;
    }
}
