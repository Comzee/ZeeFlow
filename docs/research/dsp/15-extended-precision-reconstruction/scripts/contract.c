/* SPDX-License-Identifier: MIT */
/* topic 15: what GCC's default contraction and -ffast-math do to the building blocks (computed here).
   gcc -O2 -march=x86-64-v3 [-ffp-contract=off | -ffast-math | -mfpmath=387] contract.c -lquadmath */
#include <stdio.h>
#include <quadmath.h>
#define NI __attribute__((noinline))
static volatile double sink;
NI void split(double a,double*h,double*l){double c=134217729.0*a;*h=c-(c-a);*l=a-*h;}
NI void dekker(double a,double b,double*p,double*e){double ah,al,bh,bl;split(a,&ah,&al);split(b,&bh,&bl);*p=a*b;*e=((ah*bh-*p)+ah*bl+al*bh)+al*bl;}
NI void two_sum(double a,double b,double*s,double*e){*s=a+b;double v=*s-a;*e=(a-(*s-v))+(b-v);}
NI void two_prod(double a,double b,double*p,double*e){*p=a*b;*e=__builtin_fma(a,b,-*p);}
int main(void){unsigned long long s=88172645463325252ull;int bs=0,bd=0,bf=0,N=1000000;double wd=0;
  for(int i=0;i<N;i++){double r[2];for(int k=0;k<2;k++){s^=s<<13;s^=s>>7;s^=s<<17;r[k]=((long long)s)*0x1p-63*(k?1:0x1p-20*(1<<(s%20)));}
    double p,e;two_sum(r[0],r[1],&p,&e);if((__float128)p+e!=(__float128)r[0]+r[1])bs++;
    dekker(r[0],r[1],&p,&e);__float128 t=(__float128)r[0]*r[1];if((__float128)p+e!=t){bd++;double x=fabsq(((__float128)p+e-t)/t);if(x>wd)wd=x;}
    two_prod(r[0],r[1],&p,&e);if((__float128)p+e!=t)bf++;}
  printf("of %d random pairs: TwoSum wrong %d, Dekker product wrong %d (worst relative error %.1e), FMA product wrong %d\n",N,bs,bd,wd,bf);return 0;}
