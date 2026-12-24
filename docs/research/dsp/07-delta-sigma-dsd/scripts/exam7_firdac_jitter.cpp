// SPDX-License-Identifier: MIT
// exam7_firdac_jitter.cpp - white clock jitter in a plain 1-bit NRZ DAC against an N-tap equal-weight FIR DAC (all taps on one edge).
// Jitter error per clock = delta_n * (x[n] - x[n-1]), x = the analog level sequence. White delta: error power density ~ E[(dx)^2].
// Prints 10log10 of E[(dy)^2] (raw) over E[(dx)^2] (FIR) at equal signal gain. Stream: 7th order, corner 140 kHz, DSD256, 1 kHz.
// Build: g++ -O3 -march=native -std=c++17 exam7_firdac_jitter.cpp -o /tmp/dsd-build/exam7
#include "examcore.hpp"
int main() { double fs = 256 * 44100.; for (double A : {.05, .5, .7}) { EF l(butter(7, 140e3, fs, legendre_zeros(7, 20000))); Rng r(3); long N = 1 << 22; vd y(N); double raw = 0; for (long n = 0; n < N; n++) { double u = A * sin(2 * PI * fmod(1000. * n / fs, 1)), v = l.in(u); y[n] = v + .3 * std::max(0., 1 - fabs(u) / .5) * r.u() >= 0 ? 1 : -1; l.upd(u, y[n]); if (n) raw += pow(y[n] - y[n - 1], 2); } raw /= N - 1; printf("A %.2f raw E[dy^2] %.3f |", A, raw); for (int T : {8, 16, 32, 64, 128}) { double e = 0; for (long n = T; n < N; n++) e += pow((y[n] - y[n - T]) / T, 2); e /= N - T; printf(" %d taps %.1f dB", T, dB(raw / e)); } printf("\n"); } }
