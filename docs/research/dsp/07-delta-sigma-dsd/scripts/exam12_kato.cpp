// SPDX-License-Identifier: MIT
// exam12_kato.cpp - Kato's tables (AES preprint 5615, 2002, tables 1 and 2) against our pruned tree: is there a noise-shaping ceiling at |NTF(-1)| = 2 (1 bit)?
// 5th-order Butterworth high-pass NTF, all zeros at DC, DSD64. (a) uniform white-noise input, noise density at 10 kHz in his unit (dB relative to
// white noise of 0 dB SACD power, i.e. power 1/8); (b) 1 kHz sine at 0.5, SNR in 20 kHz, to compare with Janssen 2010 ch. 12.
// PT is copied from exam3_lookahead.cpp. Build: g++ -O3 -march=native -std=c++17 exam12_kato.cpp -o /tmp/dsd-build/exam12
#include "examcore.hpp"
static const double R = 44100, fs = 64 * R;
struct PT { int M, S, W, L; double b1[4], b2[4], a1[4], a2[4], bv[8], h1; std::vector<double> z, zn, zc, cost, cn; std::vector<uint64_t> h, hn; long k = 0, lost = 0; double vb = 0; int nact;
  PT(const Ntf& t, int M_, int Lw) : M(M_), L(Lw * 64) { EF e(t); S = e.S; W = Lw; for (int i = 0; i < S; i++) { b1[i] = e.b1[i]; b2[i] = e.b2[i]; a1[i] = e.a1[i]; a2[i] = e.a2[i]; }
    double x = 1; h1 = 0; for (int i = 0; i < S; i++) { double o = x; bv[2 * i] = b1[i] * x - a1[i] * o; bv[2 * i + 1] = b2[i] * x - a2[i] * o; h1 += bv[2 * i]; x = o; }
    z.assign(M * 8, 0); zn = z; zc = z; cost.assign(M, 1e30); cn = cost; h.assign((size_t)M * W, 0); hn = h; cost[0] = 0; nact = 1; }
  struct C { double c; int p, y; };
  // consumes u[k] and u[k+1]; returns the symbol decided L samples ago (0 during start-up)
  inline int step(double u, double un) { C s[129]; int n = 0;
    for (int m = 0; m < nact; m++) { const double* a = &z[m * 8]; double* q = &zc[m * 8]; double p = 0; for (int i = 0; i < S; i++) p += a[2 * i]; double x = -(u + p), sm = 0; if (m == 0) vb = -x;
      for (int i = 0; i < S; i++) { double o = x + a[2 * i]; q[2 * i] = b1[i] * x - a1[i] * o + a[2 * i + 1]; q[2 * i + 1] = b2[i] * x - a2[i] * o; sm += q[2 * i]; x = o; }
      for (int y = -1; y <= 1; y += 2) { double v = un + sm + y * h1, c = cost[m] + v * v; if (n == M && c >= s[n - 1].c) continue; int j = n < M ? n++ : n - 1; while (j > 0 && s[j - 1].c > c) { s[j] = s[j - 1]; j--; } s[j] = {c, m, y}; } }
    int w = (k >> 6) % W; uint64_t bit = 1ULL << (k & 63); int out = 0; bool full = k >= L; if (full) out = (h[(size_t)s[0].p * W + w] & bit) ? 1 : -1;
    double base = s[0].c; int o = 0; for (int i = 0; i < n; i++) { const uint64_t* hp = &h[(size_t)s[i].p * W]; if (full && (((hp[w] & bit) ? 1 : -1) != out)) { lost++; continue; }
      const double* q = &zc[s[i].p * 8]; double* d = &zn[o * 8]; for (int j = 0; j < 8; j++) d[j] = q[j] + s[i].y * (j < 2 * S ? bv[j] : 0); cn[o] = s[i].c - base; uint64_t* hd = &hn[(size_t)o * W]; memcpy(hd, hp, W * 8); hd[w] = s[i].y > 0 ? hd[w] | bit : hd[w] & ~bit; o++; }
    nact = o; z.swap(zn); cost.swap(cn); h.swap(hn); k++; return out; } };
static Ntf dc5(double G, double* fc) { double lo = 2e4, hi = 9e5; Ntf t; for (int i = 0; i < 50; i++) { double m = .5 * (lo + hi); t = butter(5, m, fs, {0, 0, 0}); t.z.assign(5, 1.0); (std::abs(std::pow(cd(-2), 5) / [&] { cd h = 1; for (auto p : t.p) h *= -1.0 - p; return h; }()) < G ? lo : hi) = m; } *fc = lo; return t; }
// returns NaN on overload; mode 0: density at 10 kHz, mode 1: SNR
static double go(const Ntf& t, int M, int mode, double lev) { PT p(t, M, 32); const int lg = 20; long N = 1L << lg, skip = 65536; Rng g(7); std::vector<double> u(N + skip + p.L + 2); double w = 2 * PI * lround(1000. * N / fs) / N;
  for (size_t i = 0; i < u.size(); i++) u[i] = mode ? .5 * sin(w * i) : sqrt(.125 * pow(10, lev / 10) * 12) * g.u(); vd e(N);
  for (long n = 0; n < N + skip + p.L; n++) { int o = p.step(u[n], u[n + 1]); if (fabs(p.vb) > 100) return NAN; long j = n - p.L; if (j >= skip) e[j - skip] = mode ? o : o - u[j]; }
  if (mode) return measure(e, fs, lround(1000. * N / fs), 20, 20000, 20).snr;
  vd P = rfft_power(e); double df = fs / N, a = 0; long c = 0; for (long k = lround(9000 / df); k <= lround(11000 / df); k++) { a += P[k] * pow(10000 / (k * df), 10); c++; } return dB(a / c / 1.0 * (N / 2) / .125); }
int main() { double G[] = {1.25, 1.5, 1.75, 2, 2.25, 2.5, 3, 3.5}; printf("|NTF(-1)|"); for (double g : G) printf(" %7.2f", g); printf("\ncorner kHz"); for (double g : G) { double f; dc5(g, &f); printf(" %7.0f", f / 1e3); }
  printf("\n(a) noise density at 10 kHz, dB SACD\n"); for (int M : {1, 8, 32}) for (double l : {-96., -20., -6., 3.}) { printf("M %2d in %4.0f", M, l); for (double g : G) { double f; Ntf t = dc5(g, &f); printf(" %7.1f", go(t, M, 0, l)); fflush(stdout); } printf("\n"); }
  printf("(b) SNR, 1 kHz at 0.5, 20 kHz\n"); for (int M : {1, 8, 32, 64}) { printf("M %2d       ", M); for (double g : G) { double f; Ntf t = dc5(g, &f); printf(" %7.1f", go(t, M, 1, 0)); fflush(stdout); } printf("\n"); } }
