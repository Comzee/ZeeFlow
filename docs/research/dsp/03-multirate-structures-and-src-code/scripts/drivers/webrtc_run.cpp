// SPDX-License-Identifier: MIT
// webrtc_run FSIN FSOUT : webrtc::SincResampler (real sinc_resampler.cc, C convolution path) on raw f64 stdin
#include "io.h"
#include "common_audio/resampler/sinc_resampler.h"
struct S: webrtc::SincResamplerCallback{std::vector<double>x;size_t p=0;void Run(size_t n,float*d)override{for(size_t i=0;i<n;i++)d[i]=p<x.size()?(float)x[p++]:0.f;}};
int main(int c,char**v){S s;s.x=rd();double fi=atof(v[1]),fo=atof(v[2]);webrtc::SincResampler r(fi/fo,512,&s);
 std::vector<float> y((size_t)(s.x.size()*fo/fi));for(size_t i=0;i+256<=y.size();i+=256)r.Resample(256,&y[i]);wr(std::vector<double>(y.begin(),y.end()));}
