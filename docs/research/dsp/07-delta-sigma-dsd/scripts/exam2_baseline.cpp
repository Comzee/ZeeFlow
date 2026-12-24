// SPDX-License-Identifier: MIT
// exam2_baseline.cpp - is the topic's recommended baseline (7th order, corner 200 kHz at DSD256, RPDF +-0.15
// in the loop) stable to +3.1 dB SACD (0.714)? The topic measured its MSA (0.76) undithered on 2^19 samples.
// (a) escape time at a fixed level: 1 kHz sine of amplitude A, dithered, 8 seeds, cap 3e8 samples (27 s of DSD256); the mean time to
//     |v| > 100 is estimated as (total samples run) / (escapes) (exponential escape law, Risbo 1994 s3.5).
// (b) corner scan, DSD256, 5th and 7th order: max|NTF|, A_min, Gaussian MSA, slow-ramp MSA (1e-8 per sample) without and with
//     dither (worst of DC and 1 kHz, 3 seeds), SNR and in-band noise with dither at A = 0.5.
// (c) the effect of the dither width on MSA and in-band noise (7th order, 200 kHz).
// Build: g++ -O3 -march=native -std=c++17 exam2_baseline.cpp -o /tmp/dsd-build/exam2
#include "examcore.hpp"
static const double R = 44100, B = 20000;
static double ramp(EF l, double fs, bool dc, double rate, double d, uint64_t seed) { l.reset(); Rng r(seed); cd o = 1, s = std::polar(1.0, 2 * PI * 1000 / fs); double A = 0; long n = 0;
  while (A < .999) { A += rate; double u = A; if (!dc) { o *= s; if (!(++n & 1023)) o /= std::abs(o); u = A * o.imag(); } double v = l.in(u); if (fabs(v) > 100) return A; l.upd(u, v + d * r.u() >= 0 ? 1 : -1); } return .999; }
static long esc(EF l, double fs, double A, double d, uint64_t seed, long cap) { l.reset(); Rng r(seed); cd o = 1, s = std::polar(1.0, 2 * PI * 1000 / fs);
  for (long n = 0; n < cap; n++) { o *= s; if (!(n & 1023)) o /= std::abs(o); double u = A * std::min(1.0, n / 1e5) * o.imag(), v = l.in(u); if (fabs(v) > 100) return n; l.upd(u, v + d * r.u() >= 0 ? 1 : -1); } return -1; }
static Meas snr(EF l, double fs, double A, double d, int lg) { long N = 1L << lg, k0 = lround(1000. * N / fs); vd y(N); l.reset(); Rng r(3); for (long n = 0; n < N; n++) { double u = A * sin(2 * PI * k0 * (double)n / N), v = l.in(u); if (fabs(v) > 100) return {0, 0, 0, NAN}; y[n] = v + d * r.u() >= 0 ? 1 : -1; l.upd(u, y[n]); } return measure(y, fs, k0); }
int main() { double fs = 256 * R;
  printf("(a) escape time, DSD256 7th order corner 200 kHz, 1 kHz sine, RPDF p-p d; seconds of DSD256 time\n");
  for (double d : {0.0, .3}) for (double A : {.5, .55, .6, .64, .66, .68, .70, .714, .74, .76}) { EF l(butter(7, 200e3, fs, legendre_zeros(7, B))); long tot = 0; int e = 0; long cap = 300000000;
      for (int s = 1; s <= 8; s++) { long n = esc(l, fs, A, d, s, cap); if (n < 0) tot += cap; else { tot += n; e++; } if (d == 0 && s == 1 && n < 0) { break; } }
      if (e) printf("  d %.1f A %.3f: %d escapes, mean time %.3g s\n", d, A, e, tot / fs / e); else printf("  d %.1f A %.3f: no escape in %.0f s\n", d, A, tot / fs); fflush(stdout); }
  printf("(b) corner scan DSD256: order corner Hinf Amin Gauss | ramp MSA d=0, d=0.3 | A=0.5 d=0.3: in-band noise dB, SNR, THD\n");
  for (int n : {5, 7}) for (double fc : {80e3, 100e3, 120e3, 140e3, 160e3, 180e3, 200e3, 250e3}) { Ntf t = butter(n, fc, fs, legendre_zeros(n, B)); EF l(t); Crit c = criteria(l); double m[2];
      for (int k = 0; k < 2; k++) { m[k] = 1; for (int s = 1; s <= (k ? 3 : 1); s++) for (bool dc : {true, false}) m[k] = std::min(m[k], ramp(l, fs, dc, 1e-8, k ? .3 : 0, s)); }
      Meas q = snr(l, fs, .5, .3, 21); printf("  %d %3.0fk %.3f %.3f %.3f | %.3f %.3f | %.1f %.1f %.1f\n", n, fc / 1e3, hinf(t), c.Amin, c.msa, m[0], m[1], q.noise, q.snr, q.thd); fflush(stdout); }
  printf("(c) dither width, 7th order 200 kHz: d(p-p) ramp-MSA(1e-8, worst of DC/1k, 3 seeds) noise at A=0.01, A=0.5\n");
  for (double d : {0., .05, .1, .2, .3, .5, .7, 1.}) { EF l(butter(7, 200e3, fs, legendre_zeros(7, B))); double m = 1; for (int s = 1; s <= 3; s++) for (bool dc : {true, false}) m = std::min(m, ramp(l, fs, dc, 1e-8, d, s));
      printf("  %.2f %.3f %.1f %.1f\n", d, m, snr(l, fs, .01, d, 21).noise, snr(l, fs, .5, d, 21).noise); fflush(stdout); } }
