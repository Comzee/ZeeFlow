// SPDX-License-Identifier: MIT
// silk_run FSIN FSOUT FORENC : Opus/SILK silk_resampler (16-bit) on raw f64 stdin (|x|<=1)
#include "io.h"
#include <cmath>
extern "C"{
#include "SigProc_FIX.h"
#include "resampler_structs.h"
}
int main(int c,char**v){auto x=rd();int fi=atoi(v[1]),fo=atoi(v[2]);silk_resampler_state_struct st;if(silk_resampler_init(&st,fi,fo,atoi(v[3]))){fprintf(stderr,"init\n");return 1;}
 int ib=fi/100,ob=fo/100;std::vector<opus_int16> a(ib),b(ob);std::vector<double> y;
 for(size_t i=0;i+ib<=x.size();i+=ib){for(int k=0;k<ib;k++)a[k]=(opus_int16)lrint(x[i+k]*32767);silk_resampler(&st,b.data(),a.data(),ib);for(int k=0;k<ob;k++)y.push_back(b[k]/32767.0);}wr(y);}
