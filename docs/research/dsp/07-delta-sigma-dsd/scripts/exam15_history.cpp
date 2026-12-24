// SPDX-License-Identifier: MIT
// exam15_history.cpp - does the look-ahead history length L hold at small inputs? (Harpe 2003, ch. 2 s3.5: his needed latency triples from amplitude 0.5 to 1e-6.)
// Pruned tree of exam3, SDM2-like loop at DSD64, 1 kHz sine, 2^20 samples: paths dropped per sample by the convergence check. About 50 s.
// Build: g++ -O3 -march=native -std=c++17 exam15_history.cpp -o /tmp/dsd-build/exam15
#define EXAM3_NO_MAIN
#include "exam3_lookahead.cpp"
int main() { double f = 64 * R; Ntf t = butter(5, 100e3, f, {0, 11.9e3, 20.1e3}); printf("M, amplitude | dropped per sample at L 256 512 1024 2048 4096\n"); for (int M : {4, 16, 32}) for (double A : {.5, .05, 1e-3, 1e-5, 1e-7, 0.}) { printf("  %2d %.0e |", M, A); for (int w : {4, 8, 16, 32, 64}) { PT p(t, M, w); double un = 0; for (long n = 0; n < (1 << 20); n++) { double u = un; un = A * sin(2 * PI * 1000 * (n + 1) / f); p.step(u, un); if (n == p.L + 65536) p.lost = 0; } printf(" %.5f", (double)p.lost / ((1 << 20) - p.L - 65536)); } printf("\n"); fflush(stdout); } }
