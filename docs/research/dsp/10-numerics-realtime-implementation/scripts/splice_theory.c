/* SPDX-License-Identifier: MIT */
/* splice_theory.c: helper for splice_theory.py. (1) the 7th-order 1-bit error-feedback loop of modsplit.c with its state
 * exposed; (2) the same NTF realised with a chain of integrators (CIFF, STF = 1) in binary64, in binary32, and in binary32
 * with the first ND integrators carried as float-float pairs; (3) a multi-bit error-feedback quantiser with
 * NTF = (1 - z^-1)^L in exact integer arithmetic (the sequential reference for the prefix-sum form).
 * Build: gcc -O2 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o splice_theory.so splice_theory.c -lm
 */
#include <math.h>
#include <stdint.h>
#include <string.h>
#define NSEC 4
#define NS 8
static const double SOS[NSEC][4] = {
    {-1, 0, -0.83433764772127927, 0},
    {-2, 1, -1.6941671306887391, 0.72203039936096958},
    {-2, 1, -1.7699277079294824, 0.79903697959644926},
    {-2, 1, -1.892201937961562, 0.9233222035035481}};

/* one linear update s <- A s + b e */
void lin_update(double *z, double e) {
    double x = e;
    for (int s = 0; s < NSEC; s++) {
        double o = x + z[2 * s];
        z[2 * s] = SOS[s][0] * x - SOS[s][2] * o + z[2 * s + 1];
        z[2 * s + 1] = SOS[s][1] * x - SOS[s][3] * o;
        x = o;
    }
}
/* run n samples from state z (updated in place); if st != NULL store the state BEFORE each sample (n x 8) */
void run_ef(const double *u, double *y, long n, double *z, double *st) {
    for (long k = 0; k < n; k++) {
        if (st) memcpy(st + NS * k, z, NS * sizeof(double));
        double v = u[k] + z[0] + z[2] + z[4] + z[6];
        y[k] = v >= 0 ? 1.0 : -1.0;
        lin_update(z, y[k] - v);
    }
}
/* minimum over k of d' Q d with d = sa[k] - sb[k]; returns the index, *best gets the value */
long best_splice(const double *sa, const double *sb, long n, const double *Q, double *best) {
    long ib = 0; double b = 1e300;
    for (long k = 0; k < n; k++) {
        double d[NS], q = 0;
        for (int i = 0; i < NS; i++) d[i] = sa[NS * k + i] - sb[NS * k + i];
        for (int i = 0; i < NS; i++) for (int j = 0; j < NS; j++) q += d[i] * Q[NS * i + j] * d[j];
        if (q < b) { b = q; ib = k; }
    }
    *best = b; return ib;
}

/* CIFF chain: x1 += u - y; x_{i+1} += x_i (delaying); v = u + sum a_i x_i; y = sign(v); NTF = 1/(1 + sum a_i/(z-1)^i) */
#define ORD 7
double ciff_d(const double *u, double *y, long n, const double *a) {
    double x[ORD] = {0}, vm = 0;
    for (long k = 0; k < n; k++) {
        double v = u[k]; for (int i = 0; i < ORD; i++) v += a[i] * x[i];
        y[k] = v >= 0 ? 1.0 : -1.0; if (fabs(v) > vm) vm = fabs(v);
        for (int i = ORD - 1; i > 0; i--) x[i] += x[i - 1];
        x[0] += u[k] - y[k];
    }
    return vm;
}
/* binary32; the first nd integrators are float-float (hi, lo) accumulated with TwoSum. uhi + ulo = the input as a float pair */
double ciff_f(const double *u, double *y, long n, const double *ad, int nd, int pair_input) {
    float x[ORD] = {0}, l[ORD] = {0}, a[ORD]; double vm = 0;
    for (int i = 0; i < ORD; i++) a[i] = (float)ad[i];
    for (long k = 0; k < n; k++) {
        float uh = (float)u[k], ul = pair_input ? (float)(u[k] - (double)uh) : 0.0f;
        float v = uh; for (int i = 0; i < ORD; i++) v += a[i] * x[i];
        float yy = v >= 0 ? 1.0f : -1.0f; y[k] = yy; if (fabs(v) > vm) vm = fabs(v);
        for (int i = ORD - 1; i >= 0; i--) {
            float inh, inl;
            if (i) { inh = x[i - 1]; inl = i - 1 < nd ? l[i - 1] : 0.0f; }
            else { inh = uh - yy; float bb = inh - uh; inl = ((uh - (inh - bb)) + (-yy - bb)) + ul; }
            if (i < nd) {
                float s = x[i] + inh, bb = s - x[i], e = (x[i] - (s - bb)) + (inh - bb);
                e += l[i] + inl; float t = s + e; l[i] = e - (t - s); x[i] = t;
            } else x[i] += inh;
        }
    }
    return vm;
}

/* integer error feedback: samples x (in units of 2^-F LSB), NTF = (1 - z^-1)^L, dither d, output y in LSB */
void ef_int(const int64_t *x, const int64_t *d, int64_t *y, long n, int L, int F, const int64_t *c) {
    int64_t e[16] = {0};
    for (long k = 0; k < n; k++) {
        int64_t w = x[k]; for (int i = 1; i <= L; i++) w += c[i] * e[i - 1];
        int64_t q = (w + d[k] + ((int64_t)1 << (F - 1))) >> F;
        for (int i = L - 1; i > 0; i--) e[i] = e[i - 1];
        e[0] = (q << F) - w; y[k] = q;
    }
}
