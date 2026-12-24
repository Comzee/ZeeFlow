/* SPDX-License-Identifier: MIT */
/* topic 15: kronecker_conv.c timed as a WHOLE filter: 16 phases, packing, product, unpacking, one correct rounding of every output
   (nearest, ties to even, 52 fraction bits, stored as binary64) and interleaving. The rounded words are checked against a direct integer sum.
   x16 interpolator for 44.1 kHz, 12,337 taps (771 per phase), taps rounded to Q168, 24-bit input, no rounding anywhere.
   X = sum x_i 2^(256 i), H = sum h_j 2^(256 j), X*H holds every output of the phase in its own 256-bit field.
   Checked against a direct integer sum.   Build: gcc -O3 -march=x86-64-v3 -o kronecker_full kronecker_full.c -lgmp -lm */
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
  L*x=calloc(B*W,8),*h=calloc(16*P*W,8),*X=calloc(B*W,8),*H=calloc(P*W,8),*Y=calloc((B+P)*W,8);size_t NO=B-P+1;double*out=malloc(NO*16*8);
  for(size_t i=0;i<B;i++){long v=(long)gmp_urandomm_ui(r,1ul<<24)-(1<<23);for(int j=0;j<W;j++)x[i*W+j]=j?(L)(v>>63):(L)v;}
  mpz_t z;mpz_init(z);for(int i=0;i<16*P;i++){double t=fabs((i/P+1)/17.+i%P-P/2)*M_PI;mpz_urandomb(z,r,168);mpz_fdiv_q_ui(z,z,(unsigned long)ceil(t));size_t n=0;L b[W]={0};mpz_export(b,&n,-1,8,0,0,z);if(i&1)mpn_neg(b,b,W);memcpy(h+i*W,b,sizeof b);}
  double best=1e9,bm=0;for(int k=0;k<5;k++){double t=now(),tm=0;int sx=pack(X,x,B);for(int ph=0;ph<16;ph++){int sg=sx^pack(H,h+ph*P*W,P);double q=now();mpn_mul(Y,X,B*W,H,P*W);tm+=now()-q;if(sg)mpn_neg(Y,Y,(B+P)*W);
      /* output m in field m: value = field + borrow of the field below; scale 2^-(168+23); round to 2^-52: drop 139 bits */
      for(size_t o=0;o<NO;o++){size_t m=o+P-1;L b[W];memcpy(b,Y+m*W,sizeof b);if((long)Y[m*W-1]<0)mpn_add_1(b,b,W,1);
        L low=b[2]&0x7ff,half=0x400;L hi=(b[2]>>11)|(b[3]<<53);int up=low>half||(low==half&&((b[0]|b[1])||(hi&1)));out[16*o+ph]=(double)((long)hi+up)*0x1p-52;}}
    t=now()-t;if(t<best){best=t;bm=tm;}}
  int bad=0;for(int q=0;q<3200;q++){int ph=q&15;size_t o=(size_t)(q/16)*(NO-1)/199,m=o+P-1;mpz_t s,u;mpz_inits(s,u,NULL);for(int j=0;j<P;j++){L b[W];memcpy(b,h+(ph*P+j)*W,sizeof b);int n=(long)b[W-1]<0;if(n)mpn_neg(b,b,W);mpz_import(u,W,-1,8,0,0,b);if(n)mpz_neg(u,u);mpz_mul_si(u,u,(long)x[(m-j)*W]);mpz_add(s,s,u);}
    mpz_t f,g;mpz_inits(f,g,NULL);mpz_fdiv_q_2exp(f,s,139);mpz_fdiv_r_2exp(g,s,139);mpz_mul_2exp(g,g,1);mpz_t one;mpz_init_set_ui(one,1);mpz_mul_2exp(one,one,139);int cm=mpz_cmp(g,one);if(cm>0||(cm==0&&mpz_odd_p(f)))mpz_add_ui(f,f,1);bad+=(mpz_get_d(f)*0x1p-52)!=out[16*o+ph];mpz_clears(s,u,f,g,one,NULL);}
  double ns=best/(16.*NO)*1e9;printf("block %6zu inputs (%4.0f ms at 44.1k), 16 phases x %d taps, Q168, 24-bit input: %5.0f ns per output in all (big product %4.0f, packing, unpacking and rounding %3.0f), %.2fx real time; %d of 3200 rounded outputs differ from the direct integer sum\n",B,B/44.1,P,ns,bm/(16.*NO)*1e9,ns-bm/(16.*NO)*1e9,1e9/705600/ns,bad);return bad!=0;}
