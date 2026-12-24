/* SPDX-License-Identifier: MIT */
/* Minimax (Parks-McClellan) Type I low-pass in IEEE quad precision (113 bits), for 200-300 dB designs at 10^2..10^4
 * taps (computed here).  Barycentric exchange; the first reference is the analytic one of the
 * isolated-edge limit, extrema at b_j = sqrt(j^2 + (D/2)^2) bins from the cutoff (optimal-design-methods.md s.3.3),
 * which makes it converge in a few iterations at any length without "reference scaling".
 * Built and run by remez_quad.py.   args: M fpass fstop K density [tapfile]     (fpass, fstop in cycles/sample,
 * K = delta_p/delta_s, N = 2M+1).  Prints: N D As Ap  gap(dB) iterations, where the true minimax lies within `gap`. */
#include <quadmath.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <omp.h>
typedef __float128 Q;
static void bw(const Q *x, int n, Q *w) {           /* barycentric weights, exponent-tracked */
  long *e = malloc(n * sizeof(long)); long emax = -(1L << 60);
#pragma omp parallel for schedule(static)
  for (int k = 0; k < n; k++) {
    Q p = 1; long ex = 0;
    for (int j = 0; j < n; j++) if (j != k) {
      p *= 2 * (x[k] - x[j]);
      if ((j & 15) == 15) { int t; p = frexpq(p, &t); ex += t; }
    }
    int t; p = frexpq(p, &t); ex += t; w[k] = 1 / p; e[k] = -ex;
  }
  for (int k = 0; k < n; k++) if (e[k] > emax) emax = e[k];
  for (int k = 0; k < n; k++) w[k] = (e[k] - emax < -16000) ? 0 : ldexpq(w[k], (int)(e[k] - emax));
  free(e);
}
static Q ev(const Q *x, const Q *w, const Q *c, int n, Q t) {
  Q a = 0, b = 0;
  for (int k = 0; k < n; k++) { Q d = t - x[k]; if (d == 0) return c[k]; d = w[k] / d; a += d * c[k]; b += d; }
  return a / b;
}
int main(int ac, char **av) {
  int M = atoi(av[1]); double fp = atof(av[2]), fs = atof(av[3]), K = atof(av[4]); int dens = atoi(av[5]);
  int N = 2 * M + 1, r = M + 2; double fc = (fp + fs) / 2, D = N * (fs - fp), h = D / 2;
  Q pi = M_PIq, wp = 2 * pi * strtoflt128(av[2], 0), ws = 2 * pi * strtoflt128(av[3], 0);
  int n1 = (int)(dens * (M + 1.0) * 2 * fp) + 8, n2 = (int)(dens * (M + 1.0) * (1 - 2 * fs)) + 8, G = n1 + n2;
  Q *x = malloc(G * sizeof(Q)), *E = malloc(G * sizeof(Q));
  for (int i = 0; i < n1; i++) x[i] = cosq(wp * i / (n1 - 1));
  for (int i = 0; i < n2; i++) x[n1 + i] = cosq(ws + (pi - ws) * i / (n2 - 1));
  int *ext = malloc((G + 2) * sizeof(int)), *nx = malloc((G + 2) * sizeof(int));
  double Bp = 2.0 * M * fc, Bs = 2.0 * M * (0.5 - fc);     /* distances from the cutoff to 0 and pi in bins */
  int rp = (int)lround(sqrt(Bp * Bp - h * h) ) + 1; int rs = r - rp;
  double tp = sqrt(Bp * Bp - h * h) / (rp - 1), ts = sqrt(Bs * Bs - h * h) / (rs - 1);
  for (int j = 0; j < rp; j++) { double b = sqrt(j * tp * j * tp + h * h); int i = (int)lround((fc - b / (2.0 * M)) / fp * (n1 - 1));
    if (i < 0) i = 0; if (i > n1 - 1) i = n1 - 1; ext[rp - 1 - j] = i; }
  for (int j = 0; j < rs; j++) { double b = sqrt(j * ts * j * ts + h * h); int i = (int)lround((fc + b / (2.0 * M) - fs) / (0.5 - fs) * (n2 - 1));
    if (i < 0) i = 0; if (i > n2 - 1) i = n2 - 1; ext[rp + j] = n1 + i; }
  for (int i = 1; i < r; i++) if (ext[i] <= ext[i - 1]) ext[i] = ext[i - 1] + 1;
  Q *xe = malloc(r * sizeof(Q)), *w = malloc(r * sizeof(Q)), *c = malloc(r * sizeof(Q)), del = 0, em = 0; int it;
  for (it = 1; it <= 40; it++) {
    for (int i = 0; i < r; i++) xe[i] = x[ext[i]];
    bw(xe, r, w);
    Q a = 0, b = 0;
    for (int i = 0; i < r; i++) { int p = ext[i] < n1; if (p) a += w[i]; b += (i & 1 ? -w[i] : w[i]) * (p ? 1 : 1 / (Q)K); }
    del = a / b;
    for (int i = 0; i < r; i++) { int p = ext[i] < n1; c[i] = (p ? 1 : 0) - (i & 1 ? -del : del) * (p ? 1 : 1 / (Q)K); }
    bw(xe, r - 1, w);
#pragma omp parallel for schedule(dynamic, 64)
    for (int i = 0; i < G; i++) { int p = i < n1; E[i] = (p ? 1 : (Q)K) * ((p ? 1 : 0) - ev(xe, w, c, r - 1, x[i])); }
    em = 0; for (int i = 0; i < G; i++) if (fabsq(E[i]) > em) em = fabsq(E[i]);
    double conv = (double)(em / fabsq(del) - 1);
    if (getenv("RV")) fprintf(stderr, "it %d delta %.6e emax %.6e\n", it, (double)del, (double)em);
    if (conv < 1e-5) break;
    int n = 0;
    for (int i = 0; i < G; i++) {
      int L = (i == 0 || i == n1), R = (i == n1 - 1 || i == G - 1); Q a0 = fabsq(E[i]);
      if ((L || E[i] * E[i - 1] <= 0 || a0 > fabsq(E[i - 1])) && (R || E[i] * E[i + 1] <= 0 || a0 >= fabsq(E[i + 1]))) {
        if (n && (E[i] > 0) == (E[nx[n - 1]] > 0)) { if (a0 > fabsq(E[nx[n - 1]])) nx[n - 1] = i; } else nx[n++] = i;
      }
    }
    int lo = 0;
    while (n - lo > r) { if (n - lo == r + 1) { if (fabsq(E[nx[lo]]) < fabsq(E[nx[n - 1]])) lo++; else n--; }
      else { int m = lo; for (int i = lo; i < n; i++) if (fabsq(E[nx[i]]) < fabsq(E[nx[m]])) m = i;   /* drop smallest + neighbour */
        if (m == lo) lo++; else if (m == n - 1) n--; else { int q = fabsq(E[nx[m - 1]]) < fabsq(E[nx[m + 1]]) ? m - 1 : m;
          memmove(nx + q, nx + q + 2, (n - q - 2) * sizeof(int)); n -= 2; } } }
    if (n - lo < r) { printf("N=%d D=%.3f FAILED: %d extrema of %d\n", N, D, n - lo, r); return 1; }
    int same = !memcmp(ext, nx + lo, r * sizeof(int));
    memcpy(ext, nx + lo, r * sizeof(int)); if (same) break;
  }
  double As = -20 * log10((double)fabsq(del) / K), Ap = -20 * log10((double)fabsq(del));
  printf("N=%6d D=%7.3f K=%.0e As=%8.3f Ap=%8.3f gap=%.1e dB it=%d\n", N, D, K, As, Ap, 20 * log10((double)(em / fabsq(del))), it);
  fflush(stdout);
  if (ac > 6) {                               /* taps: inverse DFT of A at 2 pi j/N; written as double-double hi lo */
    Q *A = malloc((M + 1) * sizeof(Q)), *ct = malloc(N * sizeof(Q));
    for (int j = 0; j < N; j++) ct[j] = cosq(2 * pi * j / N);
#pragma omp parallel for schedule(dynamic, 16)
    for (int j = 0; j <= M; j++) A[j] = ev(xe, w, c, r - 1, ct[j]);
    FILE *f = fopen(av[6], "w");
    for (int k = 0; k <= M; k++) { Q s = A[0] / 2; long q = 0; for (int j = 1; j <= M; j++) { q += k; if (q >= N) q -= N; s += A[j] * ct[q]; }
      s = 2 * s / N; double hi = (double)s, lo = (double)(s - hi); fprintf(f, "%.17g %.17g\n", hi, lo); }
    fclose(f);
  }
  return 0;
}
