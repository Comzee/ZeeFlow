// SPDX-License-Identifier: MIT
// exam1_stability.cpp - is a loop's maximum stable amplitude (MSA) found on a short sine the real one?
// Method after Risbo 1994 (ex. 6.2, 7.2): the input amplitude rises linearly from 0 at a rate r per sample; the MSA is
// the amplitude at which |v| first exceeds 100 (v = quantiser input; healthy loops stay below ~3; 10 gives the same
// answer, printed once). Signals (peak = amplitude): DC, 1 kHz sine, 19 kHz sine, 19+20 kHz pair, programme-like noise
// (white noise through a one-pole 1 kHz + 2-pole 20 kHz low-pass, clipped at 4 sigma = its peak).
// Column "short" is the topic's own method: bisection on 2^17 samples of 1 kHz sine.
// Criteria columns: max|NTF|, Risbo's A_min (min over quantiser gain K of ||NTF_K||_2^2), the MSA the Gaussian
// criterion predicts from it, and S_min (min over K of ||NTF_K||_1; <= 3 guarantees zero-input stability).
#include "examcore.hpp"
static const double Y = 1.0;
struct Sig { int kind; double fs; long n = 0; Rng r{5}; double p1 = 0, l1 = 0, l2 = 0, a1, a2, g; double w1, w2; cd o1 = 1, o2 = 1, s1, s2;
  Sig(int k, double fs_) : kind(k), fs(fs_) { a1 = 1 - exp(-2 * PI * 1000 / fs); a2 = 1 - exp(-2 * PI * 20000 / fs); s1 = std::polar(1.0, 2 * PI * (k == 1 ? 1000. : 19000.) / fs); s2 = std::polar(1.0, 2 * PI * 20000. / fs);
    if (k == 4) { double v = 0; Rng q(9); double x = 0, y = 0, z = 0; for (long i = 0; i < 4000000; i++) { x += a1 * (q.u() - x); y += a2 * (x - y); z += a2 * (y - z); v += z * z; } g = 0.25 / sqrt(v / 4e6); } }
  inline double next() { n++; switch (kind) { case 0: return 1; case 1: case 2: o1 *= s1; if (!(n & 1023)) o1 /= std::abs(o1); return o1.imag();
      case 3: o1 *= s1; o2 *= s2; if (!(n & 1023)) { o1 /= std::abs(o1); o2 /= std::abs(o2); } return .5 * (o1.imag() + o2.imag());
      default: p1 += a1 * (r.u() - p1); l1 += a2 * (p1 - l1); l2 += a2 * (l1 - l2); return std::clamp(l2 * g, -1., 1.); } } };
template <class L> double ramp(L l, double fs, int kind, double rate, double dith, uint64_t seed, double lim = 100) { l.reset(); Sig s(kind, fs); Rng r(seed); double A = 0; while (A < .999) { A += rate; double u = A * s.next(), v = l.in(u); if (fabs(v) > lim) return A; double y = v + dith * r.u() >= 0 ? Y : -Y; l.upd(u, y); } return .999; }
template <class L> bool hold(L l, double fs, double A, long N) { l.reset(); Sig s(1, fs); for (long i = 0; i < N; i++) { double u = A * s.next(), v = l.in(u); if (fabs(v) > 100) return false; l.upd(u, v >= 0 ? Y : -Y); } return true; }
template <class L> void row(const char* name, L l, double fs, double H) {
  Crit c = criteria(l); double lo = 0, hi = .95; for (int i = 0; i < 9; i++) { double m = .5 * (lo + hi); (hold(l, fs, m, 1 << 17) ? lo : hi) = m; }
  printf("%-28s %5.2f %5.2f %5.2f %6.2f | %5.3f |", name, H, c.Amin, c.msa, c.Smin, lo);
  for (double r : {1e-6, 1e-7, 1e-8, 1e-9}) printf(" %5.3f", ramp(l, fs, 0, r, 0, 1)); printf(" |");
  for (double r : {1e-7, 1e-9}) printf(" %5.3f", ramp(l, fs, 1, r, 0, 1)); printf(" |");
  for (int k : {2, 3, 4}) printf(" %5.3f", ramp(l, fs, k, 1e-8, 0, 1)); printf(" |");
  for (int k : {0, 1, 4}) printf(" %5.3f", ramp(l, fs, k, 1e-8, .3, 2)); printf("\n"); fflush(stdout); }
int main(int argc, char** argv) {
  const double R = 44100; double B = 20000;
  printf("%-28s %5s %5s %5s %6s | %5s | %-23s | %-11s | %-17s | RPDF 0.3 p-p, 1e-8\n", "loop", "Hinf", "Amin", "Gaus", "Smin", "short", "DC ramp 1e-6 -7 -8 -9", "1k 1e-7 -9", "19k 19+20k noise");
  for (double rs : {85.5, 105.5, 110.}) { Ntf t = cheby2(5, rs, 1. / 64); char n[40]; sprintf(n, "Risbo cheby2 5th Rs %.1f", rs); row(n, EF(t), 64 * 48000., hinf(t)); }
  for (double H : {1.3, 1.5, 1.7}) for (int n : {3, 5, 7, 9}) { if (H == 1.7 && n == 9) continue; Ntf t = butter_hinf(n, H, 64 * R, legendre_zeros(n, B)); char s[40]; sprintf(s, "DSD64 %dth Butter H%.1f", n, H); row(s, EF(t), 64 * R, H); }
  { Ntf t = butter(5, 100e3, 64 * R, {0, 11.9e3, 20.1e3}); row("DSD64 SDM2-like (Janssen)", EF(t), 64 * R, hinf(t)); }
  struct Q { int m, n; double fc; }; for (Q q : {Q{256, 5, 200e3}, Q{256, 7, 100e3}, Q{256, 7, 200e3}, Q{512, 7, 400e3}, Q{1024, 7, 400e3}}) { Ntf t = butter(q.n, q.fc, q.m * R, legendre_zeros(q.n, B)); char s[40]; sprintf(s, "DSD%d %dth corner %.0fk", q.m, q.n, q.fc / 1e3); row(s, EF(t), q.m * R, hinf(t)); }
  Ntf t = butter(7, 200e3, 256 * R, legendre_zeros(7, B)); printf("threshold check (7th 200k DSD256, DC 1e-8): |v|>10 %.4f  |v|>100 %.4f\n", ramp(EF(t), 256 * R, 0, 1e-8, 0, 1, 10), ramp(EF(t), 256 * R, 0, 1e-8, 0, 1, 100));
}
