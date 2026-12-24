// SPDX-License-Identifier: MIT
// kfr_run FSIN FSOUT QUALITY(4 draft,6 low,8 normal,10 high,12 perfect) : KFR 7 samplerate_converter<double> on raw f64 stdin
#include <kfr/base.hpp>
#include <kfr/dsp.hpp>
#include "io.h"
using namespace kfr;
int main(int c,char**v){auto x=rd();long fi=atol(v[1]),fo=atol(v[2]);auto r=resampler<double>(static_cast<resample_quality>(atoi(v[3])),fo,fi);
 size_t pad=(size_t)r.get_delay()*fi/fo+64;univector<double> in(x.size()+pad,0.0);for(size_t i=0;i<x.size();i++)in[i]=x[i];
 univector<double> out((size_t)((double)x.size()*fo/fi));r.process(out,in);std::vector<double> y(out.begin(),out.end());wr(y);}
