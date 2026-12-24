// SPDX-License-Identifier: MIT
// Impulse and 997 Hz sine through r8brain-free-src CDSPResampler (computed here).
// build: g++ -O2 -I<r8brain dir> r8b_imp.cpp -o r8b_imp -lpthread
// usage: r8b_imp <src_rate> <dst_rate> <transband%> <atten_dB> <phase 0=lin 1=min> <imp|sine> > out.f64
#include "CDSPResampler.h"
#include <cstdio>
#include <cstdlib>
#include <cmath>
#include <vector>
int main(int argc, char** argv) {
  double fi = atof(argv[1]), fo = atof(argv[2]), tb = atof(argv[3]), at = atof(argv[4]);
  int ph = atoi(argv[5]); bool imp = argv[6][0] == 'i';
  int n = imp ? 16384 : 88200;
  std::vector<double> x(n, 0.0);
  if (imp) x[8192] = 1.0; else for (int i = 0; i < n; i++) x[i] = pow(10, -1/20.) * sin(2*M_PI*997*i/fi);
  const int blk = 1024;
  r8b::CDSPResampler rs(fi, fo, blk, tb, at, ph ? r8b::fprMinPhase : r8b::fprLinearPhase);
  long need = (long)ceil(n * fo / fi);
  std::vector<double> y; y.reserve(need + 16);
  std::vector<double> z(blk, 0.0);
  long pos = 0;
  while ((long)y.size() < need) {
    double* in; int l;
    if (pos < n) { l = std::min(blk, n - (int)pos); in = &x[pos]; pos += l; } else { l = blk; in = &z[0]; }
    double* op; int k = rs.process(in, l, op);
    for (int i = 0; i < k && (long)y.size() < need; i++) y.push_back(op[i]);
  }
  fwrite(&y[0], sizeof(double), y.size(), stdout);
  fprintf(stderr, "latency(in samples) %d\n", rs.getInLenBeforeOutPos(0));
  return 0;
}
