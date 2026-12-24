// SPDX-License-Identifier: MIT
// examcore.hpp - the second core (C++), written independently of sdmcore.c / sdmlib.py so the two check
// each other. NTF design (Butterworth / inverse-Chebyshev high-pass by bilinear transform, Legendre zeros), loops,
// NTF norms as functions of the quantiser gain, FFT measurement. Memory < 100 MB, one thread.
// Build: g++ -O3 -march=native -std=c++17 X.cpp -o /tmp/dsd-build/X
#pragma once
#include <algorithm>
#include <cmath>
#include <complex>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <string>
#include <vector>
typedef std::complex<double> cd;
typedef std::vector<double> vd;
static const double PI = 3.14159265358979323846;

struct Rng { uint64_t s; Rng(uint64_t x = 1) { s = x * 0x9E3779B97F4A7C15ULL ^ 88172645463325252ULL; for (int i = 0; i < 8; i++) u(); }
  inline double u() { s ^= s >> 12; s ^= s << 25; s ^= s >> 27; return (double)((s * 2685821657736338717ULL) >> 11) * (1.0 / 9007199254740992.0) - 0.5; } };  // [-0.5, 0.5)

struct Ntf { std::vector<cd> z, p; };
static vd legendre_zeros(int n, double fb) {               // zero frequencies >= 0 (roots of P_n scaled to fb)
  vd r; for (int i = 0; i < (n + 1) / 2; i++) { double x = cos(PI * (i + 0.75) / (n + 0.5));
    for (int k = 0; k < 100; k++) { double a = 1, b = x; for (int j = 2; j <= n; j++) { double c = ((2 * j - 1) * x * b - (j - 1) * a) / j; a = b; b = c; }
      double d = n * (x * b - a) / (x * x - 1); double dx = b / d; x -= dx; if (fabs(dx) < 1e-16) break; }
    r.push_back(fabs(x) < 1e-12 ? 0 : x * fb); } return r; }
static std::vector<cd> zeros_at(const vd& f, double fs) { std::vector<cd> z; for (double x : f) { if (x < 1e-9) z.push_back(1.0);
    else { z.push_back(std::polar(1.0, 2 * PI * x / fs)); z.push_back(std::polar(1.0, -2 * PI * x / fs)); } } return z; }
static std::vector<cd> butter_hp_poles(int n, double fc, double fs) { std::vector<cd> p; double w = tan(PI * fc / fs);
  for (int k = 0; k < n; k++) { cd s = std::polar(1.0, PI * (2.0 * k + n + 1) / (2 * n)); cd sh = w / s; p.push_back((1.0 + sh) / (1.0 - sh)); } return p; }
static Ntf butter(int n, double fc, double fs, const vd& zf) { return Ntf{zeros_at(zf, fs), butter_hp_poles(n, fc, fs)}; }
static Ntf cheby2(int n, double rs, double fbn) {           // fbn = stop-band edge relative to fs/2 (MATLAB cheby2(n,rs,fbn,'high'))
  Ntf t; double w = tan(PI * fbn / 2), eps = 1 / sqrt(pow(10, rs / 10) - 1), mu = asinh(1 / eps) / n;
  for (int k = 0; k < n; k++) { double th = PI * (2.0 * k + 1) / (2 * n); cd s1 = cd(-sinh(mu) * sin(th), cosh(mu) * cos(th)); // cheby1 pole
    cd ps = w * s1; t.p.push_back((1.0 + ps) / (1.0 - ps));  // low-pass type 2 pole = 1/s1, high-pass: w/(1/s1)
    double c = cos(th); if (fabs(c) < 1e-12) t.z.push_back(1.0); else { cd zs = cd(0, w * c); t.z.push_back((1.0 + zs) / (1.0 - zs)); } }
  return t; }
static double hinf(const Ntf& t) { double m = 0; for (int i = 0; i <= 20000; i++) { cd z = std::polar(1.0, PI * i / 20000.0), h = 1; for (auto a : t.z) h *= z - a; for (auto a : t.p) h /= z - a; m = std::max(m, std::abs(h)); } return m; }
// max|NTF| is not monotonic in the corner: below the zeros it rises again. Scan down from the top for the lowest corner still on
// the rising branch, then bisect there (a bisection from 1e-5 fs collapses to its lower end: a bug of an earlier version).
static Ntf butter_hinf(int n, double H, double fs, const vd& zf, double* fcout = nullptr) { double hi = .45 * fs, lo = hi, prev = 1e300;
  for (double f = .45 * fs; f > 1e-5 * fs; f *= .96) { double h = hinf(butter(n, f, fs, zf)); if (h > prev) break; prev = h; lo = f; if (h <= H) break; hi = f; }
  if (prev > H) { if (fcout) *fcout = -1; return butter(n, lo, fs, zf); }                       // no design of this family reaches H
  for (int i = 0; i < 50; i++) { double m = sqrt(lo * hi); if (hinf(butter(n, m, fs, zf)) > H) hi = m; else lo = m; } if (fcout) *fcout = lo; return butter(n, lo, fs, zf); }

struct EF {                                                 // error feedback, monic SOS, transposed DF-II
  int S = 0; double b1[8], b2[8], a1[8], a2[8], s1[8], s2[8]; double v = 0;
  EF() {} EF(const Ntf& t) { auto grp = [](std::vector<cd> r) { std::vector<std::pair<double, double>> g; vd re; std::vector<cd> cx;
      for (auto c : r) if (c.imag() > 1e-13) cx.push_back(c); else if (fabs(c.imag()) <= 1e-13) re.push_back(c.real());
      std::sort(cx.begin(), cx.end(), [](cd a, cd b) { return std::arg(a) > std::arg(b); });
      for (auto c : cx) g.push_back({-2 * c.real(), std::norm(c)}); while (re.size() >= 2) { double a = re.back(); re.pop_back(); double b = re.back(); re.pop_back(); g.push_back({-(a + b), a * b}); }
      if (re.size()) g.push_back({-re[0], 0}); return g; };
    auto zg = grp(t.z), pg = grp(t.p); S = std::max(zg.size(), pg.size()); zg.resize(S); pg.resize(S);
    for (int i = 0; i < S; i++) { b1[i] = zg[i].first; b2[i] = zg[i].second; a1[i] = pg[i].first; a2[i] = pg[i].second; } reset(); }
  void reset() { memset(s1, 0, sizeof s1); memset(s2, 0, sizeof s2); }
  inline double in(double u) { double p = 0; for (int i = 0; i < S; i++) p += s1[i]; return v = u + p; }
  inline void upd(double, double y) { double x = y - v; for (int i = 0; i < S; i++) { double o = x + s1[i]; s1[i] = b1[i] * x - a1[i] * o + s2[i]; s2[i] = b2[i] * x - a2[i] * o; x = o; } } };

// Impulse response of NTF_K (quantiser replaced by y = K v + q): two-norm squared A(K), one-norm S(K)   [Risbo94 eqs 6.7, 7.9]
template <class L> static void norms(L l, double K, double& A, double& S1, int n = 60000) { l.reset(); A = S1 = 0; for (int k = 0; k < n; k++) { double v = l.in(0), y = K * v + (k == 0); l.upd(0, y); A += y * y; S1 += fabs(y); if (!(A < 1e6)) { A = S1 = 1e9; return; } } }
static double agauss(double m) { double lo = 0, hi = 10; for (int i = 0; i < 80; i++) { double x = .5 * (lo + hi); (erf(x) < m ? lo : hi) = x; } double g = exp(-2 * lo * lo) * 2 / PI; return (1 - m * m) / (1 - m * m - g); } // [Risbo94 6.9, 6.15]
struct Crit { double Amin, Kmin, Smin, msa; };
template <class L> static Crit criteria(const L& l) { Crit c{1e9, 0, 1e9, 0}; for (double K = 0.1; K < 4; K *= 1.02) { double A, S; norms(l, K, A, S); if (A < c.Amin) { c.Amin = A; c.Kmin = K; } c.Smin = std::min(c.Smin, S); }
  if (agauss(1e-6) <= c.Amin) c.msa = 0; else { double lo = 0, hi = .9999; for (int i = 0; i < 60; i++) { double m = .5 * (lo + hi); (agauss(m) > c.Amin ? lo : hi) = m; } c.msa = lo; } return c; }

// ---- FFT and measurement
static void fft(std::vector<cd>& a) { size_t n = a.size(); for (size_t i = 1, j = 0; i < n; i++) { size_t b = n >> 1; for (; j & b; b >>= 1) j ^= b; j ^= b; if (i < j) std::swap(a[i], a[j]); }
  std::vector<cd> w(n / 2); for (size_t i = 0; i < n / 2; i++) w[i] = std::polar(1.0, -2 * PI * (double)i / (double)n);
  for (size_t len = 2; len <= n; len <<= 1) { size_t h = len / 2, st = n / len; for (size_t i = 0; i < n; i += len) for (size_t j = 0; j < h; j++) { cd u = a[i + j], v = a[i + j + h] * w[j * st]; a[i + j] = u + v; a[i + j + h] = u - v; } } }
static vd rfft_power(const vd& x, bool window = true, double beta = 38) { // power per bin; band sum = power in band (Kaiser window, main lobe +-13 bins)
  size_t N = x.size(), M = N / 2; std::vector<cd> a(M); double w2 = 0; auto bes = [](double t) { double s = 1, q = 1; for (int k = 1; k < 200; k++) { q *= (t / 2 / k) * (t / 2 / k); s += q; if (q < 1e-18 * s) break; } return s; }; double i0 = bes(beta);
  for (size_t i = 0; i < N; i++) { double w = 1; if (window) { double t = 2.0 * i / (N - 1) - 1; w = bes(beta * sqrt(std::max(0.0, 1 - t * t))) / i0; } w2 += w * w; if (i & 1) a[i / 2].imag(x[i] * w); else a[i / 2].real(x[i] * w); }
  fft(a); vd P(M + 1); for (size_t k = 0; k <= M; k++) { cd z = a[k % M], c = std::conj(a[(M - k) % M]); cd X = .5 * (z + c) + std::polar(1.0, -2 * PI * (double)k / (double)N) * cd(0, -.5) * (z - c); P[k] = std::norm(X) * (k && k < M ? 2 : 1) / ((double)N * w2); } return P; }
struct Meas { double sig, noise, thd, snr; };
static double dB(double x) { return 10 * log10(std::max(x, 1e-300)); }
static Meas measure(const vd& y, double fs, long k0, double f1 = 20, double f2 = 20000, int g = 16) { vd P = rfft_power(y); double df = fs / y.size(); double s = 0, h = 0, n = 0; long inb = 0, used = 0;
  std::vector<char> ex(P.size(), 0); for (long k = std::max(0L, k0 - g); k <= k0 + g; k++) { s += P[k]; ex[k] = 1; }
  for (int m = 2; m <= 9 && m * k0 * df <= f2; m++) for (long k = std::max(0L, m * k0 - g); k <= m * k0 + g; k++) { h += P[k]; ex[k] = 1; }
  long kl = std::max((long)ceil(f1 / df), (long)g); /* skip the DC main lobe */ for (long k = kl; k * df <= f2; k++) { inb++; if (!ex[k]) { n += P[k]; used++; } } n *= f2 / df / used; return {dB(s), dB(n), dB(h) - dB(s), dB(s) - dB(n)}; }
