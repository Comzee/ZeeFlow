/* SPDX-License-Identifier: MIT */
/* topic 15: independent check of ladder_replica.py (computed here). MPFR and GMP in place of mpmath, own I0 series, all 16 phases,
   NC signals per rung, 16 x MO outputs per signal, reference computed at two precisions.
   Build: gcc -O2 -ffp-contract=off -I<mpfr>/src -o ladder_check ladder_check.c -l:libmpfr.so.6 -lgmp -lm */
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <gmp.h>
#include "mpfr.h"
#define R MPFR_RNDN
#define PREC 640
#define L 16
#define MO 64
#define NC 14
static const double EDGE=.9809;
static double lg(mpfr_t v){mpfr_t t;mpfr_init2(t,64);mpfr_abs(t,v,R);if(mpfr_zero_p(t)){mpfr_clear(t);return -INFINITY;}mpfr_log10(t,t,R);double d=20*mpfr_get_d(t,R);mpfr_clear(t);return d;}
static void i0(mpfr_t o,mpfr_t z2q){/* sum (z^2/4)^k/(k!)^2 */mpfr_t t;mpfr_init2(t,PREC);mpfr_set_ui(t,1,R);mpfr_set_ui(o,1,R);for(unsigned k=1;k<4000;k++){mpfr_mul(t,t,z2q,R);mpfr_div_ui(t,t,k,R);mpfr_div_ui(t,t,k,R);mpfr_add(o,o,t,R);if(mpfr_get_exp(t)<mpfr_get_exp(o)-PREC)break;}mpfr_clear(t);}
static gmp_randstate_t rs;
typedef struct{int n;double f[5],a[5];mpfr_t p[5];}Sig;
/* value of the signal at (num/16) input samples, at precision prec */
static void sig(mpfr_t o,Sig*s,long num,int prec){mpfr_t t,pi,q;mpfr_inits2(prec,t,pi,q,(mpfr_ptr)0);mpfr_const_pi(pi,R);mpfr_set_zero(o,1);
  for(int i=0;i<s->n;i++){mpfr_set_d(t,s->f[i],R);mpfr_div_ui(t,t,48000,R);mpfr_mul_si(t,t,num,R);mpfr_div_ui(t,t,L,R);mpfr_add(t,t,s->p[i],R);mpfr_mul(t,t,pi,R);mpfr_mul_2ui(t,t,1,R);mpfr_cos(q,t,R);mpfr_mul_d(q,q,s->a[i],R);mpfr_add(o,o,q,R);}mpfr_clears(t,pi,q,(mpfr_ptr)0);}
typedef struct{double sum;double worst;double med[NC];double mx;}Acc;
static int cmp(const void*a,const void*b){double x=*(double*)a,y=*(double*)b;return (x>y)-(x<y);}
static void report(const char*n,double v[NC],double mx){double w=-1e9,five=v[NC-1],s[NC];for(int i=0;i<NC;i++){s[i]=v[i];if(v[i]>w)w=v[i];}qsort(s,NC,8,cmp);printf("   %-46s five tones %8.1f   median %8.1f   worst case %8.1f   largest sample %8.1f\n",n,five,s[NC/2],w,mx);fflush(stdout);}
int main(void){gmp_randinit_default(rs);gmp_randseed_ui(rs,1717);
  Sig S[NC];double fr[]={50,997,3000,7919,12000,15013,17500,20000,21500,22800,23300,EDGE*24000};
  for(int c=0;c<NC;c++){S[c].n=c==NC-1?5:c==NC-2?2:1;for(int i=0;i<5;i++){mpfr_init2(S[c].p[i],PREC);mpfr_urandomb(S[c].p[i],rs);S[c].a[i]=1;S[c].f[i]=c<12?fr[c]:0;}}
  S[12].f[0]=50;S[12].a[0]=.5;S[12].f[1]=20000;S[12].a[1]=.5;{double f[]={1000,7919,15013,20011,EDGE*24000};for(int i=0;i<5;i++){S[13].f[i]=f[i];S[13].a[i]=.2;}}
  printf("%d signals (12 full-scale tones 50 Hz to %.1f Hz, one pair, the five tones of ladder_replica.py), %d outputs each; rms error dBFS per signal\n",NC,EDGE*24000,L*MO);
  struct{int N;int nf;int F[4][3];int f64;int words;}T[]={{19777,0,{{0}},1,1},{23841,2,{{66,88,88},{65,87,87}},0,0},{48417,2,{{128,128,128},{127,127,127}},0,0},{60033,4,{{160,160,160},{167,167,167},{168,168,168},{176,176,176}},0,1},{58817,2,{{175,175,175},{191,191,191}},0,0}};
  mpfr_t t,u,pi,ib,e;mpfr_inits2(PREC,t,u,pi,ib,e,(mpfr_ptr)0);mpfr_const_pi(pi,R);mpz_t ac,z;mpz_inits(ac,z,(mpz_ptr)0);
  for(unsigned ti=0;ti<sizeof T/sizeof*T;ti++){int N=T[ti].N,c=(N-1)/2,K=c/L+1,W=2*K+1;double D=N*(1-EDGE)/L;
    printf("\nN = %d, D = %.2f, beta = pi D/2 = %.2f\n",N,D,M_PI*D/2);
    mpfr_t*H=malloc(L*W*sizeof*H);for(int i=0;i<L*W;i++){mpfr_init2(H[i],PREC);mpfr_set_zero(H[i],1);}
    mpfr_t b2;mpfr_init2(b2,PREC);mpfr_set_d(b2,D,R);mpfr_mul(b2,b2,pi,R);mpfr_div_2ui(b2,b2,2,R);mpfr_sqr(b2,b2,R);/* (beta/2)^2 */ i0(ib,b2);
    for(int n=0;n<=c;n++){mpfr_t*h=0;/* w */mpfr_set_si(t,2*n,R);mpfr_div_ui(t,t,N,R);mpfr_sqr(t,t,R);mpfr_ui_sub(t,1,t,R);mpfr_mul(t,t,b2,R);i0(u,t);mpfr_div(u,u,ib,R);
      if(n){if(n%L==0)mpfr_set_zero(u,1);else{mpfr_set_ui(t,n,R);mpfr_div_ui(t,t,L,R);mpfr_mul(t,t,pi,R);mpfr_div(u,u,t,R);mpfr_sin(t,t,R);mpfr_mul(u,u,t,R);}}
      /* h at t = k + ph/16 */for(int s=0;s<2;s++){int m=s?-n:n;int ph=((m%L)+L)%L,k=(m-ph)/L;h=&H[ph*W+k+K];mpfr_set(*h,u,R);}}
    double ideal[NC],refchk=-1e9,mxi=-1e9;double fx[6][NC],mxf[6];for(int i=0;i<6;i++)mxf[i]=-1e9;double wd[4][NC];double mxw[4]={-1e9,-1e9,-1e9,-1e9};
    double *hd=malloc(L*W*8);for(int i=0;i<L*W;i++)hd[i]=mpfr_get_d(H[i],R);
    mpz_t*Hz=malloc(L*W*sizeof(mpz_t)),*Xz=malloc((MO+2*K+1)*sizeof(mpz_t));for(int i=0;i<L*W;i++)mpz_init(Hz[i]);
    int NX=MO+2*K+1;mpfr_t*X=malloc(NX*sizeof*X);double*xd=malloc(NX*8);for(int i=0;i<NX;i++){mpfr_init2(X[i],PREC);mpz_init(Xz[i]);}
    mpfr_t*Rf=malloc(L*MO*sizeof*Rf);for(int i=0;i<L*MO;i++)mpfr_init2(Rf[i],PREC);
    for(int cc=0;cc<NC;cc++){for(int i=0;i<NX;i++){sig(X[i],&S[cc],(long)(i-K)*L,PREC);xd[i]=mpfr_get_d(X[i],R);}
      for(int o=0;o<L*MO;o++){sig(Rf[o],&S[cc],o,PREC);if(o%97==0){mpfr_t q;mpfr_init2(q,1000);sig(q,&S[cc],o,1000);mpfr_sub(q,q,Rf[o],R);double d=lg(q);if(d>refchk)refchk=d;mpfr_clear(q);}}
      #define LOOP(stmt,store,mxv) {double s2=0,big=-1e9;double es[L*MO];for(int o=0;o<L*MO;o++){int ph=o%L,m=o/L;stmt;mpfr_sub(e,t,Rf[o],R);double d=lg(e);es[o]=d;if(d>big)big=d;}for(int o=0;o<L*MO;o++)s2+=pow(10,(es[o]-big)/10);store=big+10*log10(s2/(L*MO));if(big>mxv)mxv=big;}
      if(cc>=NC-2||ti==0||ti==4){LOOP({mpfr_set_zero(t,1);for(int k=-K;k<=K;k++)if(!mpfr_zero_p(H[ph*W+k+K])&&m-k+K>=0&&m-k+K<NX){mpfr_mul(u,H[ph*W+k+K],X[m-k+K],R);mpfr_add(t,t,u,R);}},ideal[cc],mxi)}else ideal[cc]=-1e9;
      if(T[ti].f64){LOOP({double s=0;for(int k=K;k>0;k--){double a=hd[ph*W+k+K]*(m-k+K>=0?xd[m-k+K]:0);double b=hd[ph*W-k+K]*(m+k+K<NX?xd[m+k+K]:0);s+=b;s+=a;}s+=hd[ph*W+K]*xd[m+K];mpfr_set_d(t,s,R);},fx[4][cc],mxf[4])
        LOOP({double s=0;for(int k=-K;k<=K;k++)if(m-k+K>=0&&m-k+K<NX)s+=hd[ph*W+k+K]*xd[m-k+K];mpfr_set_d(t,s,R);},fx[5][cc],mxf[5])}
      for(int q=0;q<T[ti].nf;q++){int*F=T[ti].F[q];for(int i=0;i<L*W;i++){mpfr_mul_2ui(t,H[i],F[1],R);mpfr_get_z(Hz[i],t,R);}for(int i=0;i<NX;i++){mpfr_mul_2ui(t,X[i],F[0],R);mpfr_get_z(Xz[i],t,R);}
        LOOP({mpz_set_ui(ac,0);for(int k=-K;k<=K;k++)if(m-k+K>=0&&m-k+K<NX)mpz_addmul(ac,Hz[ph*W+k+K],Xz[m-k+K]);mpfr_set_z(t,ac,R);mpfr_div_2ui(t,t,F[0]+F[1]-F[2],R);mpfr_rint(t,t,R);mpfr_div_2ui(t,t,F[2],R);},fx[q][cc],mxf[q])}
      if(T[ti].words)for(int q=0;q<4;q++){int b=q<2?24:16;/* plain rounding, TPDF */for(int i=0;i<NX;i++){mpfr_mul_2ui(t,X[i],b-1,R);if(q&1){mpfr_t r;mpfr_init2(r,53);mpfr_urandomb(r,rs);mpfr_add(t,t,r,R);mpfr_urandomb(r,rs);mpfr_sub(t,t,r,R);mpfr_clear(r);}mpfr_get_z(Xz[i],t,R);}
        for(int i=0;i<L*W&&!q;i++){mpfr_mul_2ui(t,H[i],220,R);mpfr_get_z(Hz[i],t,R);}
        LOOP({mpz_set_ui(ac,0);for(int k=-K;k<=K;k++)if(m-k+K>=0&&m-k+K<NX)mpz_addmul(ac,Hz[ph*W+k+K],Xz[m-k+K]);mpfr_set_z(t,ac,R);mpfr_div_2ui(t,t,220+b-1,R);},wd[q][cc],mxw[q])}}
    printf("   reference at %d against 1000 bits: worst difference %.0f dBFS\n",PREC,refchk);
    if(ti==0||ti==4)report("filter alone (640-bit arithmetic)",ideal,mxi);else printf("   %-46s five tones %8.1f\n","filter alone (640-bit arithmetic)",ideal[NC-1]);
    if(T[ti].f64){report("binary64, outer taps first",fx[4],mxf[4]);report("binary64, index order",fx[5],mxf[5]);}
    for(int q=0;q<T[ti].nf;q++){char b[80];sprintf(b,"exact integers, %d x %d fraction bits -> %d",T[ti].F[q][0],T[ti].F[q][1],T[ti].F[q][2]);report(b,fx[q],mxf[q]);}
    if(T[ti].words){const char*nm[]={"24-bit input, plain rounding","24-bit input, TPDF dither","16-bit input, plain rounding","16-bit input, TPDF dither"};for(int q=0;q<4;q++)report(nm[q],wd[q],mxw[q]);}
  }return 0;}
