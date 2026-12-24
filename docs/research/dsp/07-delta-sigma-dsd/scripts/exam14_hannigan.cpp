// SPDX-License-Identifier: MIT
// exam14_hannigan.cpp - Hannigan 2018 (UBC thesis) against Risbo's criterion as stability-prediction.md uses it.
// His five discrete-time designs are rebuilt from the printed loop filters H1 (eqs 5.1-5.3, s5.3), NTF = 1/(1+H1), OSR 32, fs 6400 Hz.
// (a) norms at K = 1 and minimised over K, prediction, guarantee, lowest stable gain, in-band peak  (b) stable amplitude: 50 Hz sine by run length, DC ramps
// (c) SQNR  (d) the "2 dB low" remark: a sweep of toolbox-like designs (5th order, optimised zeros, peak gain 1.2 to 1.9), same two tests
// (e) what the 3-digit print of design 5.1 leaves open
// Build: g++ -O3 -march=native -std=c++17 exam14_hannigan.cpp -o /tmp/dsd-build/exam14
#include "examcore.hpp"
static vd mul(const vd& a, const vd& b) { vd c(a.size() + b.size() - 1, 0.); for (size_t i = 0; i < a.size(); i++) for (size_t j = 0; j < b.size(); j++) c[i + j] += a[i] * b[j]; return c; } // descending powers
static vd prod(std::vector<vd> f) { vd c{1}; for (auto& a : f) c = mul(c, a); return c; }
static std::vector<cd> roots(const vd& a) { int n = a.size() - 1; std::vector<cd> r(n); for (int i = 0; i < n; i++) r[i] = std::pow(cd(.4, .9), i);
  for (int it = 0; it < 5000; it++) for (int i = 0; i < n; i++) { cd p = a[0], q = a[0]; for (int k = 1; k <= n; k++) p = p * r[i] + a[k]; for (int j = 0; j < n; j++) if (j != i) q *= r[i] - r[j]; r[i] -= p / q; }
  for (auto& z : r) if (fabs(z.imag()) < 1e-9) z = z.real(); return r; }
static vd closed(const vd& num, const vd& den, double K) { vd c(den); size_t o = den.size() - num.size(); for (size_t i = 0; i < num.size(); i++) c[i + o] += K * num[i]; return c; }
static double radius(const vd& a) { double m = 0; for (auto z : roots(a)) m = std::max(m, std::abs(z)); return m; }
static const double F0 = 1021. / (1 << 17); // 49.85 Hz at 6400: not a divisor of fs, or the loop locks to the sine
static double peak(EF l, double A, long N, double ph, double lim) { l.reset(); double m = 0; for (long n = 0; n < N; n++) { double u = A * sin(2 * PI * F0 * (double)n + ph), v = l.in(u); m = std::max(m, fabs(v)); if (m > lim) return m; l.upd(u, v >= 0 ? 1 : -1); } return m; }
static double sineMSA(const EF& l, long N, double from = .02) { const double lim = 100; double ok = 0; for (double A = std::max(.02, from); A < 1.0001; A += .01) { for (int s = 0; s < 4; s++) if (peak(l, A, N, .37 + 1.5 * s, lim) > lim) return ok; ok = A; } return ok; }
static double ramp(EF l, double rate, double lim) { l.reset(); double A = 0; while (A < .999) { A += rate; double v = l.in(A); if (fabs(v) > lim) return A; l.upd(A, v >= 0 ? 1 : -1); } return .999; }
static double sqnr(EF l, double A) { l.reset(); const long N = 1 << 17; vd y(N); for (long n = -8192; n < N; n++) { double u = A * sin(2 * PI * F0 * n), v = l.in(u), o = v >= 0 ? 1 : -1; l.upd(u, o); if (n >= 0) y[n] = o; }
  vd P = rfft_power(y, true, 20); double s = 0, q = 0; for (long k = 12; k <= N / 64; k++) (labs(k - 1021) <= 12 ? s : q) += P[k]; return dB(s) - dB(q); }
int main() { struct D { const char* n; vd num, den; const char* his; }; auto sc = [](double g, vd a) { for (auto& x : a) x *= g; return a; };
  std::vector<D> ds{{"5.1 H-inf, 5th", sc(.799, prod({{1, -1.59, .657}, {1, -1.92, .966}})), prod({{1, -.954}, {1, -1.95, .953}, {1, -1.99, .994}}), "H-inf 1.5, in band -64 dB; stable 0.71; SQNR 86 dB at 0.62"},
    {"5.2 root locus, 5th", sc(1.80, prod({{1, -.806}, {1, -.641}, {1, -1.93, .949}})), prod({{1, -.607}, {1, -1.94, .943}, {1, -1.98, .990}}), "poles inside for K >= 0.1; stable to 1; SQNR 66 dB"},
    {"5.3 H2, 4th", sc(.599, prod({{1, -.654}, {1, -1.93, .966}})), prod({{1, -1.97, .972}, {1, -1.99, .995}}), "A < 1.79; best K 0.877; predicted 0.69; stable 0.78; SQNR 80 dB at 0.73"},
    {"5.4 one-norm, 3rd", sc(.602, {1, -1.69, .718}), prod({{1, -.891}, {1, -1.949, .955}}), "S 2.32; guaranteed 0.68; stable to 1; SQNR 59 dB"}};
  auto line = [](const char* n, const Ntf& t, const char* his) { EF l(t); double A, S; norms(l, 1, A, S); Crit c = criteria(l); double pk = 0; for (int i = 0; i <= 500; i++) { cd z = std::polar(1., PI / 32 * i / 500), h = 1; for (auto a : t.z) h *= z - a; for (auto a : t.p) h /= z - a; pk = std::max(pk, std::abs(h)); }
    printf("%s   [his: %s]\n  H-inf %.2f, in-band peak %.1f dB | K=1: A %.2f S %.2f | min over K: A %.2f at K %.3f, S %.2f | predicted %.2f, guaranteed %.2f\n", n, his, hinf(t), 2 * dB(pk), A, S, c.Amin, c.Kmin, c.Smin, c.msa, std::max(0., 3 - c.Smin));
    double s16 = sineMSA(l, 1 << 16); printf("  sine 2^13 %.2f, 2^16 %.2f, 2^20 %.2f | DC ramp 1e-6 %.3f, 1e-8 %.3f\n", sineMSA(l, 1 << 13), s16, sineMSA(l, 1 << 20, s16 - .12), ramp(l, 1e-6, 100), ramp(l, 1e-8, 100));
    double b = -99, ba = 0; for (double a = .3; a < 1.0001; a += .01) { double q = sqnr(l, a); if (q > b) { b = q; ba = a; } } printf("  SQNR best %.1f dB at %.2f; at 0.5 %.1f; at 0.95 %.1f; at 1.0 %.1f\n", b, ba, sqnr(l, .5), sqnr(l, .95), sqnr(l, 1.)); fflush(stdout); };
  for (auto& d : ds) { line(d.n, Ntf{roots(d.den), roots(closed(d.num, d.den, 1))}, d.his); double k = 1; while (k > .001 && radius(closed(d.num, d.den, k)) < 1) k *= .98; printf("  poles inside the circle from K = %.3f up to 1\n", k / .98); }
  Ntf tb = butter_hinf(5, 1.5, 6400, legendre_zeros(5, 100)); line("toolbox-like, 5th, H-inf 1.5", tb, "synthesizeNTF(5,32,1,1.5,0): in band -55 dB, stable 0.76");
  // (e) the printed coefficients of 5.1 have 3 digits: spread of its figures over random values that round to the same print
  { Rng q(4); auto j = [&](double x, double h) { return x + 2 * h * q.u(); }; double lo[3] = {9, 9, 9}, hi[3] = {-999, -999, -999}, near = 1e9, np = 0, nm = 0; for (int i = 0; i < 3000; i++) {
      vd num = sc(j(.799, 5e-4), prod({{1, j(-1.59, 5e-3), j(.657, 5e-4)}, {1, j(-1.92, 5e-3), j(.966, 5e-4)}})), den = prod({{1, j(-.954, 5e-4)}, {1, j(-1.95, 5e-3), j(.953, 5e-4)}, {1, j(-1.99, 5e-3), j(.994, 5e-4)}}); if (radius(closed(num, den, 1)) >= 1 || radius(den) >= 1) continue; Ntf t{roots(den), roots(closed(num, den, 1))};
      double g = 0, pk = 0; for (int k = 0; k <= 400; k++) { cd z = std::polar(1., k <= 200 ? PI / 32 * k / 200 : PI / 32 + PI * 31 / 32 * (k - 200) / 200), h = 1; for (auto a : t.z) h *= z - a; for (auto a : t.p) h /= z - a; g = std::max(g, std::abs(h)); if (k <= 200) pk = std::max(pk, std::abs(h)); }
      double v[2] = {g, 2 * dB(pk)}; for (int k = 0; k < 2; k++) { lo[k] = std::min(lo[k], v[k]); hi[k] = std::max(hi[k], v[k]); } double e = fabs(g - 1.5) * 20 + fabs(v[1] + 64); if (e < near) { near = e; np = v[1]; nm = g; Crit c = criteria(EF(t)); lo[2] = c.msa; hi[2] = sineMSA(EF(t), 1 << 13); } }
    printf("(e) 5.1 within its rounding: H-inf %.2f to %.2f, in-band peak %.1f to %.1f dB; nearest to his 1.5 / -64: %.2f / %.1f, predicted %.2f, sine 2^13 %.2f\n", lo[0], hi[0], lo[1], hi[1], nm, np, lo[2], hi[2]); fflush(stdout); }
  printf("(d) peak gain | Amin, predicted | sine 2^13, 2^16, 2^20 | DC ramp 1e-8\n"); for (double H : {1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9}) { EF l(butter_hinf(5, H, 6400, legendre_zeros(5, 100))); Crit c = criteria(l); printf("  %.1f | %.2f %.2f | %.2f %.2f %.2f | %.3f\n", H, c.Amin, c.msa, sineMSA(l, 1 << 13), sineMSA(l, 1 << 16), sineMSA(l, 1 << 20, sineMSA(l, 1 << 16) - .12), ramp(l, 1e-8, 100)); fflush(stdout); } }
