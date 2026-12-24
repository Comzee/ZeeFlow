// SPDX-License-Identifier: MIT
// r8b_run FSIN FSOUT TRANSBAND ATTEN PHASE : raw f64 stdin -> stdout through r8b::CDSPResampler; plan printed on stderr
#include <cstdio>
#define R8BCONSOLE(...) fprintf(stderr, __VA_ARGS__)
#include "io.h"
#include "CDSPResampler.h"
int main(int c,char**v){auto x=rd();double fi=atof(v[1]),fo=atof(v[2]);
 r8b::CDSPResampler r(fi,fo,(int)x.size(),atof(v[3]),atof(v[4]),atoi(v[5])?r8b::fprMinPhase:r8b::fprLinearPhase);
 std::vector<double> y((size_t)((double)x.size()*fo/fi)); r.oneshot(x.data(),(int)x.size(),y.data(),(int)y.size()); wr(y);}
