/* SPDX-License-Identifier: MIT */
/* sdmcore.c - delta-sigma modulator simulation core for the 07-delta-sigma-dsd research.
 *
 * Build:  gcc -O2 -shared -fPIC -o sdmcore.so sdmcore.c -lm
 * Used through ctypes by sdmlib.py. Written for this research (computed here), not taken from any product.
 *
 * Structure: error-feedback form of an arbitrary NTF H(z) = prod_s (1 + b1 z^-1 + b2 z^-2)/(1 + a1 z^-1 + a2 z^-2)
 * (monic second-order sections, transposed direct form II). With h0 = 1 the quantiser input is
 *     v[k] = u[k] + sum_{i>=1} h[i] e[k-i],   e = y - v,
 * which is the same nonlinear system as any loop-filter structure (CIFB, CIFF, CRFB, ...) with the same NTF and
 * STF = 1: the bitstream depends only on the NTF (Schreier and Temes 2005, ch. 4; checked here numerically).
 * The prediction p = sum_s z1_s is the strictly causal part of H e.
 */
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct { double b1, b2, a1, a2; } sos_t;

static inline double predict(const double *z, int S) {
    double p = 0.0;
    for (int s = 0; s < S; s++) p += z[2 * s];
    return p;
}

static inline void update(double *z, const sos_t *c, int S, double e) {
    double x = e;
    for (int s = 0; s < S; s++) {
        double y = x + z[2 * s];
        z[2 * s] = c[s].b1 * x - c[s].a1 * y + z[2 * s + 1];
        z[2 * s + 1] = c[s].b2 * x - c[s].a2 * y;
        x = y;
    }
}

/* xorshift64* uniform in [-0.5, 0.5) */
static inline double urand(uint64_t *st) {
    uint64_t x = *st;
    x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
    *st = x;
    return (double)((x * 2685821657736338717ULL) >> 11) * (1.0 / 9007199254740992.0) - 0.5;
}

static inline double quant(double v, int nlev) {
    if (nlev == 2) return v >= 0.0 ? 1.0 : -1.0;
    /* levels linspace(-1, 1, nlev), mid-rise for even nlev, mid-tread for odd */
    double step = 2.0 / (nlev - 1);
    double q = floor((v + 1.0) / step + 0.5);
    if (q < 0) q = 0;
    if (q > nlev - 1) q = nlev - 1;
    return -1.0 + q * step;
}

/* Plain modulator.
 * mode 0: no stabiliser, stop at the first |v| > vlim (returns that index, else -1)
 * mode 1: reset all states to zero when |v| > vlim (counted in stats[2])
 * mode 2: clamp v to +-vlim before the error is formed (the fed-back error stays bounded)
 * dith: amplitude of uniform dither added to v before the quantiser (0 = none; 2 draws summed if tpdf)
 * stats: [0] max |v|, [1] max |state|, [2] resets/clamps, [3] mean v^2; vout (may be NULL) gets v[k]
 */
long sdm_run(const sos_t *c, int S, const double *u, long N, int nlev, int mode, double vlim,
             double dith, int tpdf, uint64_t seed, double *y, double *stats, double *vout) {
    double z[64];
    memset(z, 0, sizeof z);
    uint64_t st = seed ? seed : 88172645463325252ULL;
    double maxv = 0, maxs = 0, events = 0, sv2 = 0;
    long bad = -1;
    for (long k = 0; k < N; k++) {
        double v = u[k] + predict(z, S);
        double av = fabs(v);
        if (av > maxv) maxv = av;
        sv2 += v * v;
        if (av > vlim) {
            if (mode == 0) { bad = k; for (long j = k; j < N; j++) y[j] = 0; break; }
            if (mode == 1) { memset(z, 0, sizeof z); v = u[k]; events++; }
            if (mode == 2) { v = v > 0 ? vlim : -vlim; events++; }
        }
        double d = 0;
        if (dith > 0) { d = urand(&st); if (tpdf) d += urand(&st); d *= dith; }
        double q = quant(v + d, nlev);
        y[k] = q;
        if (vout) vout[k] = v;
        update(z, c, S, q - v);
        for (int i = 0; i < 2 * S; i++) if (fabs(z[i]) > maxs) maxs = fabs(z[i]);
    }
    stats[0] = maxv; stats[1] = maxs; stats[2] = events; stats[3] = sv2 / (double)N;
    return bad;
}

/* Pruned-tree look-ahead 1-bit modulator (Janssen 2010, ch. 9), M parallel paths.
 * Path cost = running sum of v^2 (quantiser-input energy, Janssen eq. 5.1). Every step each path is extended with
 * -1 and +1, the M cheapest of the 2M survive (no uniqueness test; one path starts at cost 0, the others at a large
 * cost, sec. 9.2.1), the cost of the cheapest is subtracted from all. The output is the bitstream of the cheapest
 * path at the end (full trace-back: the history length L is unbounded, the upper bound of the algorithm).
 * Instability: if the cheapest candidate's |v| exceeds vlim, returns that index.
 * stats: [0] max |v| on the chosen path's candidates, [1] unused, [2] number of steps where survivors disagreed
 * at depth 'lag' (not computed: 0), [3] mean min cost increment.
 */
typedef struct { double cost; int parent; int sym; } cand_t;

static int cmpc(const void *a, const void *b) {
    double x = ((const cand_t *)a)->cost, y = ((const cand_t *)b)->cost;
    return (x > y) - (x < y);
}

long pt_run(const sos_t *c, int S, const double *u, long N, int M, double vlim, double *y, double *stats) {
    int W = 2 * S;
    double *zs = calloc((size_t)M * W, sizeof(double));
    double *zn = calloc((size_t)M * W, sizeof(double));
    double *cost = calloc((size_t)M, sizeof(double));
    cand_t *cd = malloc(sizeof(cand_t) * 2 * M);
    uint16_t *par = malloc(sizeof(uint16_t) * (size_t)N * M);
    int8_t *sym = malloc((size_t)N * M);
    if (!zs || !zn || !cost || !cd || !par || !sym) return -2;
    for (int m = 1; m < M; m++) cost[m] = 1e30;
    long bad = -1;
    double maxv = 0, sinc = 0;
    double tmp[64];
    for (long k = 0; k < N; k++) {
        double unext = (k + 1 < N) ? u[k + 1] : u[k];
        int nc = 0;
        for (int m = 0; m < M; m++) {
            double *z = zs + (size_t)m * W;
            double v = u[k] + predict(z, S);
            for (int s = 0; s < 2; s++) {
                double q = s ? 1.0 : -1.0;
                memcpy(tmp, z, sizeof(double) * W);
                update(tmp, c, S, q - v);
                double vn = unext + predict(tmp, S);
                cd[nc].cost = cost[m] + vn * vn;
                cd[nc].parent = m;
                cd[nc].sym = s;
                nc++;
            }
        }
        qsort(cd, nc, sizeof(cand_t), cmpc);
        double base = cd[0].cost;
        for (int m = 0; m < M; m++) {
            cand_t *x = &cd[m];
            double *zp = zs + (size_t)x->parent * W;
            double *zd = zn + (size_t)m * W;
            memcpy(zd, zp, sizeof(double) * W);
            double v = u[k] + predict(zp, S);
            update(zd, c, S, (x->sym ? 1.0 : -1.0) - v);
            cost[m] = (x->cost >= 1e29) ? 1e30 : x->cost - base;
            par[(size_t)k * M + m] = (uint16_t)x->parent;
            sym[(size_t)k * M + m] = (int8_t)x->sym;
        }
        double *t = zs; zs = zn; zn = t;
        /* instability check on the best path */
        double vb = u[k] + predict(zs, S);
        if (fabs(vb) > maxv) maxv = fabs(vb);
        sinc += base;
        if (fabs(vb) > vlim) { bad = k; N = k + 1; break; }
        /* keep the base cost bounded */
    }
    /* trace back from the cheapest final path (index 0 after sort) */
    int m = 0;
    for (long k = N - 1; k >= 0; k--) {
        y[k] = sym[(size_t)k * M + m] ? 1.0 : -1.0;
        m = par[(size_t)k * M + m];
    }
    stats[0] = maxv; stats[1] = 0; stats[2] = 0; stats[3] = sinc / (double)N;
    free(zs); free(zn); free(cost); free(cd); free(par); free(sym);
    return bad;
}
