// SPDX-License-Identifier: MIT
// r8b_ir FSIN FSOUT TRANSBAND ATTEN PHASE(0=lin,1=min) NIN POS : feeds an impulse at input index POS
// (NIN input samples) through r8b::CDSPResampler and writes the output as raw float64 to stdout.
#include <cstdio>
#include <cstdlib>
#include <vector>
#include "CDSPResampler.h"
int main(int c, char** v){
  double fi=atof(v[1]), fo=atof(v[2]), tb=atof(v[3]), at=atof(v[4]); int ph=atoi(v[5]); int n=atoi(v[6]); int pos=atoi(v[7]);
  std::vector<double> x(n,0.0); x[pos]=1.0;
  r8b::CDSPResampler r(fi,fo,n,tb,at, ph? r8b::fprMinPhase: r8b::fprLinearPhase);
  int olen=(int)((double)n*fo/fi);
  std::vector<double> y(olen);
  r.oneshot(x.data(), n, y.data(), olen);
  fwrite(y.data(),sizeof(double),olen,stdout);
  fprintf(stderr,"latency=%d\n", r.getInLenBeforeOutPos(0));
  return 0;}
