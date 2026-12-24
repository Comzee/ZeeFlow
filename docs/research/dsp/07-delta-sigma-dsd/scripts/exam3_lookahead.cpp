// SPDX-License-Identifier: MIT
// exam3_lookahead.cpp - the pruned-tree look-ahead modulator as Janssen specifies it (2010, s9.2: finite history
// L, convergence check, s9.5: modified insertion sort over paths kept in cost order), with two savings of our own derivation
// (look-ahead-implementation.md): the loop filter runs once per path, not twice (superposition: state(y) = state(0) + y b), and the
// output bit is read from a per-path bit ring. Reports: harmonics H3..H9 read coherently (one Hann-windowed DFT bin of the whole
// run, equivalent to Janssen's coherent averaging), in-band SNR, slow-ramp MSA, non-converged paths, ns per sample.
// Build: g++ -O3 -march=native -std=c++17 exam3_lookahead.cpp -o /tmp/dsd-build/exam3
#include "examcore.hpp"
#include <chrono>
static const double R = 44100, B0 = 20000;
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
struct Out { double h[5], snr, noise, ns, lost; bool ok; };
// lgN-sample run after a start-up of L + 2^16; harmonics by phasor accumulation with a Hann window; SNR from the first 2^20 samples.
static Out run(const Ntf& t, double fs, int M, int Lw, double A, int lgN) { PT p(t, M, Lw); long N = 1L << lgN, k0 = lround(1000. * N / fs) | 1, skip = p.L + 65536; Out r{}; vd y(1 << 20); cd acc[5] = {0, 0, 0, 0, 0}, ph[5], st[5]; for (int i = 0; i < 5; i++) { st[i] = std::polar(1.0, -2 * PI * k0 * (2. * i + 1) / N); ph[i] = 1; }
  cd hw = 1, hs = std::polar(1.0, 2 * PI / N); auto sg = [&](long n) { return A * sin(2 * PI * (double)((k0 * ((n % N + N) % N)) % N) / N); }; auto t0 = std::chrono::steady_clock::now(); double un = sg(0);
  for (long n = 0; n < N + skip; n++) { double u = un; un = sg(n + 1); int o = p.step(u, un); if (fabs(p.vb) > 100) { r.ok = false; return r; } long j = n - skip; if (j < 0) continue; if (j < (1 << 20)) y[j] = o; double q = o * (.5 - .5 * hw.real()); hw *= hs; for (int i = 0; i < 5; i++) { acc[i] += q * ph[i]; ph[i] *= st[i]; }
    if (!(j & 4095)) { hw = std::polar(1.0, 2 * PI * (double)(j + 1) / N); for (int i = 0; i < 5; i++) ph[i] = std::polar(1.0, -2 * PI * (double)((unsigned __int128)k0 * (2 * i + 1) * (j + 1) % N) / N); } }
  r.ns = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count() * 1e9 / (N + skip); double s0 = std::abs(acc[0]); r.h[0] = dB(2 * std::norm(acc[0] / (.5 * N))); for (int i = 1; i < 5; i++) r.h[i] = dB(std::norm(acc[i]) / (s0 * s0));
  // in-band noise of the first 2^20 samples: the tone is not bin-centred there; exclude +-20 bins
  Meas m = measure(y, fs, lround((double)k0 * (1 << 20) / N), 20, 20000, 20); r.snr = m.snr; r.noise = m.noise; r.lost = (double)p.lost / p.k; r.ok = true; return r; }
static double ramp(const Ntf& t, double fs, int M, double rate) { PT p(t, M, 16); double A = 0; cd o = 1, s = std::polar(1.0, 2 * PI * 1000 / fs); long n = 0; double u = 0; while (A < .999) { A += rate; o *= s; if (!(++n & 1023)) o /= std::abs(o); double un = A * o.imag(); p.step(u, un); if (fabs(p.vb) > 100) return A; u = un; } return .999; }
#ifndef EXAM3_NO_MAIN   // exam15_history.cpp includes this file for the modulator alone
int main() { double f64 = 64 * R, f256 = 256 * R; struct D { const char* n; Ntf t; double fs; }; std::vector<D> ds = {{"SDM2 (5th, 100k, res 12/20k) DSD64", butter(5, 100e3, f64, {0, 11.9e3, 20.1e3}), f64}, {"SDM1 (5th, 100k, zeros DC) DSD64", butter(5, 100e3, f64, {0, 0, 0}), f64}};
  ds[1].t.z.assign(5, 1.0);
  printf("(a) A 0.5, 2^24 samples, L 4096: M | H3 H5 H7 H9 dBc | SNR (2^20) | non-converged paths per sample | ns/sample\n");
  for (auto& d : ds) { printf("%s, Hinf %.2f\n", d.n, hinf(d.t)); for (int M : {1, 2, 4, 8, 16, 32}) { Out r = run(d.t, d.fs, M, 64, .5, 24); printf("  %2d | %.1f %.1f %.1f %.1f | %.1f | %.4f | %.0f\n", M, r.h[1], r.h[2], r.h[3], r.h[4], r.snr, r.lost, r.ns); fflush(stdout); } }
  printf("(b) history length, SDM2, M 16, A 0.5 (2^22): L | SNR | H3 | non-converged | ns\n");
  for (int w : {1, 2, 4, 8, 16, 32, 64}) { Out r = run(ds[0].t, f64, 16, w, .5, 22); printf("  %4d | %.1f | %.1f | %.4f | %.0f\n", w * 64, r.snr, r.h[1], r.lost, r.ns); fflush(stdout); }
  printf("(c) noise modulation, SDM2: M | in-band noise dB at A 0.5, 0.05, 0.005, 0.0005\n");
  for (int M : {1, 4, 16}) { printf("  %2d |", M); for (double A : {.5, .05, .005, .0005}) printf(" %.1f", run(ds[0].t, f64, M, 32, A, 20).noise); printf("\n"); fflush(stdout); }
  printf("(d) slow-ramp MSA (1 kHz, 1e-7 per sample): design | M 1 2 4 8 16 32\n");
  std::vector<D> e = {ds[0], {"7th H1.5 DSD64", butter_hinf(7, 1.5, f64, legendre_zeros(7, B0)), f64}, {"7th H2.0 DSD64", butter_hinf(7, 2.0, f64, legendre_zeros(7, B0)), f64}, {"7th 200k DSD256", butter(7, 200e3, f256, legendre_zeros(7, B0)), f256}, {"7th H1.5 (324k) DSD256", butter_hinf(7, 1.5, f256, legendre_zeros(7, B0)), f256}};
  for (auto& d : e) { printf("  %-36s", d.n); for (int M : {1, 2, 4, 8, 16, 32}) { printf(" %.3f", ramp(d.t, d.fs, M, 1e-7)); fflush(stdout); } printf("\n"); }
  printf("(e) speed, 7th order, L 1024, one thread: M | ns/sample | cores for stereo DSD64 / DSD256\n");
  for (int M : {1, 2, 4, 8, 16, 32, 64}) { Out r = run(e[1].t, f64, M, 16, .4, 20); printf("  %2d | %.0f | %.2f / %.2f\n", M, r.ns, 2 * r.ns * 1e-9 * f64, 2 * r.ns * 1e-9 * f256); fflush(stdout); } }
#endif
