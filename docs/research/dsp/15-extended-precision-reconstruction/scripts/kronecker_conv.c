/* SPDX-License-Identifier: MIT */
/* dsp-15: an exact convolver made of one big-integer multiplication per phase (Kronecker substitution), computed here.
   x16 interpolator for 44.1 kHz, 12,337 taps (771 per phase), taps rounded to Q168, 24-bit input, no rounding anywhere.
   X = sum x_i 2^(256 i), H = sum h_j 2^(256 j), X*H holds every output of the phase in its own 256-bit field.
   Checked against a direct integer sum.   Build: gcc -O3 -march=x86-64-v3 -o kronecker_conv kronecker_conv.c -lgmp -lm */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <time.h>
#include <gmp.h>
#define P 771
#define W 4
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+1e-9*t.tv_nsec;}
typedef mp_limb_t L;
/* pack signed W-limb two's-complement values into a sign-magnitude big integer; returns sign */
static int pack(L*d,const L*v,size_t n){L one=1;int cy=0;for(size_t i=0;i<n;i++){L t[W];memcpy(t,v+i*W,sizeof t);if(cy)mpn_sub_n(t,t,(L[]){one,0,0,0},W);
  cy=(long)t[W-1]<0;memcpy(d+i*W,t,sizeof t);}if(cy)mpn_neg(d,d,n*W);return cy;}
int main(int c,char**a){size_t B=c>1?atol(a[1]):16384;gmp_randstate_t r;gmp_randinit_default(r);gmp_randseed_ui(r,17);
  L*x=calloc(B*W,8),*h=calloc(P*W,8),*X=calloc(B*W,8),*H=calloc(P*W,8),*Y=calloc((B+P)*W,8);
  for(size_t i=0;i<B;i++){long v=(long)gmp_urandomm_ui(r,1ul<<24)-(1<<23);for(int j=0;j<W;j++)x[i*W+j]=j?(L)(v>>63):(L)v;}
  /* taps: random 168-bit fractions with the sinc's 1/(pi t) envelope: sizes and signs as in the real filter */
  mpz_t z;mpz_init(z);for(int i=0;i<P;i++){double t=fabs(i-P/2+.5)*M_PI;mpz_urandomb(z,r,168);mpz_fdiv_q_ui(z,z,(unsigned long)ceil(t));size_t n=0;L b[W]={0};mpz_export(b,&n,-1,8,0,0,z);if(i&1)mpn_neg(b,b,W);memcpy(h+i*W,b,sizeof b);}
  double best=1e9;int sg=0;for(int k=0;k<5;k++){double t=now();sg=pack(X,x,B)^pack(H,h,P);mpn_mul(Y,X,B*W,H,P*W);t=now()-t;if(t<best)best=t;}
  /* unpack and compare 200 outputs with the direct sum */
  if(sg)mpn_neg(Y,Y,(B+P)*W);int bad=0;for(int q=0;q<200;q++){size_t m=P+q*((B-2*P)/200);mpz_t s,u;mpz_inits(s,u,NULL);for(int j=0;j<P;j++){L b[W];memcpy(b,h+j*W,sizeof b);int n=(long)b[W-1]<0;if(n)mpn_neg(b,b,W);mpz_import(u,W,-1,8,0,0,b);if(n)mpz_neg(u,u);mpz_mul_si(u,u,(long)x[(m-j)*W]);mpz_add(s,s,u);}
    L b[W];memcpy(b,Y+m*W,sizeof b);if((long)Y[m*W-1]<0)mpn_add_1(b,b,W,1);int n=(long)b[W-1]<0;if(n)mpn_neg(b,b,W);mpz_import(u,W,-1,8,0,0,b);if(n)mpz_neg(u,u);bad+=mpz_cmp(s,u)!=0;mpz_clears(s,u,NULL);}
  double ns=best/(B-P+1)*1e9;printf("block %zu inputs x %d taps, Q168: one phase %.2f ms, %.0f ns per output, %.2fx real time at 705.6 kHz (1 core, 1 channel); %d of 200 outputs differ from the direct integer sum\n",B,P,best*1e3,ns,1e9/705600/ns,bad);return 0;}
