/* SPDX-License-Identifier: MIT */
/* dsp-15: where rounding does accumulate over hours in binary64 (computed here).
   Build: gcc -O2 -march=x86-64-v3 -ffp-contract=off -o drift drift.c -lquadmath -lm */
#include <stdio.h>
#include <stdint.h>
#include <math.h>
#include <quadmath.h>
static uint64_t s=88172645463325252ull;static inline uint64_t rn(void){s^=s<<13;s^=s>>7;s^=s<<17;return s;}
static double dB(double e){return 20*log10(fabs(e));}
int main(void){const double FS=705600;
  printf("1. phase accumulator phi += f mod 1 for a tone, binary64; phase error in cycles, and the null it leaves (20 log10(2 pi e))\n");
  double fr[3]={997/FS,10007/FS,147./160};for(int k=0;k<3;k++){double p=0,f=fr[k];uint64_t n=0;for(uint64_t m=1000000;m<=2540160000ull;m=m*(m<1e9?10:3)>2540160000ull&&m<2540160000ull?2540160000ull:m*(m<1e9?10:3)){
     for(;n<m;n++){p+=f;if(p>=1)p-=1;}__float128 t=(__float128)f*n;t-=floorq(t);double e=(double)(p-t);if(e>.5)e-=1;if(e<-.5)e+=1;printf("   f=%.9f  %11llu samples (%6.2f h)  error %10.2e  %7.1f dB\n",f,(unsigned long long)m,m/FS/3600,e,dB(2*M_PI*e));}}
  printf("2. recursive moving sum y += x[n]-x[n-16] (CIC / running sum), 24-bit-scale input times a binary64 gain; error of y, dB re 1\n");
  {double y=0,b[16]={0};uint64_t n=0;double g=1/3.;for(uint64_t m=1000000;m<=1000000000ull;m*=10){for(;n<m;n++){double x=g*((double)(int64_t)(rn()>>40)/8388608.-1);y+=x-b[n&15];b[n&15]=x;}
     __float128 t=0;for(int i=0;i<16;i++)t+=b[i];double e=(double)(y-t);printf("   %11llu samples (%5.2f h)  %8.1f dB\n",(unsigned long long)m,m/FS/3600,dB(e));}}
  printf("3. feedforward FIR error does not accumulate: see fft-and-convolution-error.md (dsp-10); integers never drift\n");return 0;}
