// SPDX-License-Identifier: MIT
// android_gen HALFLEN ATT TBWCHEAT TYPE(s16|s32|f32) : the prototype that AudioResamplerDyn's firKaiserGen (AOSP, real
// AudioResamplerFirGen.h) builds for an upsampling ratio of 16 (64 phases), written as the x16 interpolator (raw f64)
#include <cstring>
#include "utils/Compat.h"
#include "AudioResamplerFirGen.h"
#include "io.h"
using namespace android;
template<class T> void go(int hl,double att,double cheat,double sc){const int L=64;double tbw=firKaiserTbw(hl,att),h=tbw/2;double fcr=std::max(0.5*cheat-h,h);
 double a=computeWindowedSincMinimumPassbandValue(att);a*=a;std::vector<T> c((L+1)*hl);firKaiserGen(c.data(),L,hl,att,fcr,a);
 fprintf(stderr,"tbw %.5f fcr %.5f (x44.1k = %.1f Hz)\n",tbw,fcr,fcr*44100);
 std::vector<double> r;for(int k=0;k<16*hl;k++){int i=k*4;r.push_back(c[(i%L)*hl+i/L]/sc);}
 std::vector<double> y(r.rbegin(),r.rend());y.insert(y.end(),r.begin()+1,r.end());wr(y);}
int main(int c,char**v){int hl=atoi(v[1]);double A=atof(v[2]),t=atof(v[3]);if(!strcmp(v[4],"s16"))go<int16_t>(hl,A,t,32768);else if(!strcmp(v[4],"s32"))go<int32_t>(hl,A,t,2147483648.0);else go<float>(hl,A,t,1);}
