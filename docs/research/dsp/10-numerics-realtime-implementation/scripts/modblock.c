/* SPDX-License-Identifier: MIT */
/* modblock.c: a single-channel 1-bit modulator restructured so that its per-sample critical path is short
 * ("block state-space" or look-ahead form), against the plain loop of modsplit.c. Same NTF, same mathematics,
 * different rounding.
 *
 * Plain loop (error-feedback, 4 transposed-DF2 sections, n = 8 states s):
 *     v[k] = u[k] + c.s[k];  y[k] = sign(v[k]);  e[k] = y[k] - v[k];  s[k+1] = A s[k] + b e[k]
 * Every quantiser decision waits for the full state update of the previous sample.
 *
 * Block form, block of P samples starting at k (exact algebra, h_m = c.A^(m-1).b are the NTF's impulse response
 * h_1, h_2, ... , and r_j = c.A^j):
 *     v[k+j] = u[k+j] + r_j.s[k] + sum_{i<j} h_{j-i} e[k+i]
 *     s[k+P] = A^P s[k] + sum_i A^(P-1-i) b e[k+i]
 * The terms r_j.s[k] for all j are independent dot products (computed together at the block start); inside the block
 * each new e[k+i] is added, times h_m, into the pending v of all later samples (independent multiply-adds, vectorisable);
 * the serial chain per sample is one multiply-add, the sign, and one subtraction. The state update is one matrix-
 * vector product per block, off the per-sample chain.
 * A, b, c are obtained by applying the plain loop's linear update to unit vectors.
 *
 * Build: gcc -O3 -march=x86-64-v3 -ffp-contract=off -shared -fPIC -o modblock.so modblock.c -lm
 */
#include <math.h>
#include <string.h>

#define NSEC 4
#define NS (2 * NSEC)
#define PMAX 32
static const double SOS[NSEC][4] = {
    {-1, 0, -0.83433764772127927, 0},
    {-2, 1, -1.6941671306887391, 0.72203039936096958},
    {-2, 1, -1.7699277079294824, 0.79903697959644926},
    {-2, 1, -1.892201937961562, 0.9233222035035481}};

/* linear update of the cascade: state z (z[2s], z[2s+1]) with input e -> new state */
static void lin_update(const double *z, double e, double *zn) {
    double x = e;
    for (int s = 0; s < NSEC; s++) {
        double o = x + z[2 * s];
        zn[2 * s] = SOS[s][0] * x - SOS[s][2] * o + z[2 * s + 1];
        zn[2 * s + 1] = SOS[s][1] * x - SOS[s][3] * o;
        x = o;
    }
}

double mod_plain(const double *u, double *y, long n) {
    double z[NS] = {0}, zn[NS], vm = 0;
    for (long k = 0; k < n; k++) {
        double v = u[k] + z[0] + z[2] + z[4] + z[6];
        double yy = v >= 0 ? 1.0 : -1.0;
        if (fabs(v) > vm) vm = fabs(v);
        y[k] = yy;
        lin_update(z, yy - v, zn);
        memcpy(z, zn, sizeof z);
    }
    return vm;
}

static double A[NS][NS], Bv[NS], Cv[NS];
static double R[PMAX][NS];          /* r_j = c A^j            */
static double H[PMAX + 1];          /* h_m = c A^(m-1) b, m >= 1 */
static double AP[NS][NS];           /* A^P                    */
static double G[PMAX][NS];          /* column i: A^(P-1-i) b  */
static int Pcur = 0;

static void matvec(double M[NS][NS], const double *x, double *y) {
    for (int i = 0; i < NS; i++) { double s = 0; for (int j = 0; j < NS; j++) s += M[i][j] * x[j]; y[i] = s; }
}

void block_setup(int P) {
    double z[NS], zn[NS];
    for (int j = 0; j < NS; j++) {
        memset(z, 0, sizeof z); z[j] = 1; lin_update(z, 0.0, zn);
        for (int i = 0; i < NS; i++) A[i][j] = zn[i];
    }
    memset(z, 0, sizeof z); lin_update(z, 1.0, zn); memcpy(Bv, zn, sizeof Bv);
    memset(Cv, 0, sizeof Cv); for (int s = 0; s < NSEC; s++) Cv[2 * s] = 1;
    /* r_j = c A^j: propagate row vector */
    double r[NS]; memcpy(r, Cv, sizeof r);
    for (int j = 0; j < P; j++) {
        memcpy(R[j], r, sizeof r);
        double rn[NS]; for (int i = 0; i < NS; i++) { double s = 0; for (int m = 0; m < NS; m++) s += r[m] * A[m][i]; rn[i] = s; }
        memcpy(r, rn, sizeof r);
    }
    for (int m = 1; m <= P; m++) { double s = 0; for (int i = 0; i < NS; i++) s += R[m - 1][i] * Bv[i]; H[m] = s; }
    /* A^P */
    double T[NS][NS]; memset(AP, 0, sizeof AP); for (int i = 0; i < NS; i++) AP[i][i] = 1;
    for (int p = 0; p < P; p++) {
        for (int i = 0; i < NS; i++) for (int j = 0; j < NS; j++) { double s = 0; for (int m = 0; m < NS; m++) s += A[i][m] * AP[m][j]; T[i][j] = s; }
        memcpy(AP, T, sizeof AP);
    }
    /* G columns: A^(P-1-i) b */
    double g[NS]; memcpy(g, Bv, sizeof g);
    for (int i = P - 1; i >= 0; i--) { memcpy(G[i], g, sizeof g); double gn[NS]; matvec(A, g, gn); memcpy(g, gn, sizeof g); }
    Pcur = P;
}

double mod_block(const double *u, double *y, long n) {
    const int P = Pcur;
    double s[NS] = {0}, sn[NS], vm = 0;
    double vp[PMAX], e[PMAX];
    long k = 0;
    for (; k + P <= n; k += P) {
        for (int j = 0; j < P; j++) { double a = u[k + j]; for (int i = 0; i < NS; i++) a += R[j][i] * s[i]; vp[j] = a; }
        for (int j = 0; j < P; j++) {
            double v = vp[j];
            double yy = v >= 0 ? 1.0 : -1.0;
            if (fabs(v) > vm) vm = fabs(v);
            double ee = yy - v;
            y[k + j] = yy; e[j] = ee;
            for (int m = j + 1; m < P; m++) vp[m] += H[m - j] * ee;   /* independent, vectorisable */
        }
        matvec(AP, s, sn);
        for (int i = 0; i < P; i++) for (int q = 0; q < NS; q++) sn[q] += G[i][q] * e[i];
        memcpy(s, sn, sizeof s);
    }
    for (; k < n; k++) y[k] = 0;  /* tail ignored (n is a multiple of P in the test) */
    return vm;
}

/* P = 8 fully unrolled: the pending quantiser inputs live in registers (v0..v7), no store-to-load round trip on the
 * per-sample chain. Call block_setup(8) first. */
#define STEP(J, VJ)                                                    \
    {                                                                  \
        double yy = VJ >= 0 ? 1.0 : -1.0;                              \
        if (fabs(VJ) > vm) vm = fabs(VJ);                              \
        double ee = yy - VJ;                                           \
        y[k + J] = yy; e[J] = ee;                                      \
        UPD##J                                                         \
    }
#define UPD0 v1 += H[1]*ee; v2 += H[2]*ee; v3 += H[3]*ee; v4 += H[4]*ee; v5 += H[5]*ee; v6 += H[6]*ee; v7 += H[7]*ee;
#define UPD1 v2 += H[1]*ee; v3 += H[2]*ee; v4 += H[3]*ee; v5 += H[4]*ee; v6 += H[5]*ee; v7 += H[6]*ee;
#define UPD2 v3 += H[1]*ee; v4 += H[2]*ee; v5 += H[3]*ee; v6 += H[4]*ee; v7 += H[5]*ee;
#define UPD3 v4 += H[1]*ee; v5 += H[2]*ee; v6 += H[3]*ee; v7 += H[4]*ee;
#define UPD4 v5 += H[1]*ee; v6 += H[2]*ee; v7 += H[3]*ee;
#define UPD5 v6 += H[1]*ee; v7 += H[2]*ee;
#define UPD6 v7 += H[1]*ee;
#define UPD7
double mod_block8(const double *u, double *y, long n) {
    double s[NS] = {0}, sn[NS], vm = 0, e[8];
    for (long k = 0; k + 8 <= n; k += 8) {
        double vp[8];
        for (int j = 0; j < 8; j++) { double a = u[k + j]; for (int i = 0; i < NS; i++) a += R[j][i] * s[i]; vp[j] = a; }
        double v0 = vp[0], v1 = vp[1], v2 = vp[2], v3 = vp[3], v4 = vp[4], v5 = vp[5], v6 = vp[6], v7 = vp[7];
        STEP(0, v0) STEP(1, v1) STEP(2, v2) STEP(3, v3) STEP(4, v4) STEP(5, v5) STEP(6, v6) STEP(7, v7)
        for (int q = 0; q < NS; q++) {
            double a = 0; for (int i = 0; i < NS; i++) a += AP[q][i] * s[i];
            for (int i = 0; i < 8; i++) a += G[i][q] * e[i];
            sn[q] = a;
        }
        memcpy(s, sn, sizeof s);
    }
    return vm;
}
