/* SPDX-License-Identifier: MIT */
/* topic 15: independent check of shaped_floor.py (computed here). MPFR; the OUTPUT WORDS themselves (24-bit integers) minus the exact tone
   at 1400 bits are measured, not the loop's own error signal; two structures: direct form, and a cascade of second-order sections; and theory from the NTF.
   Build: gcc -O2 -I<mpfr>/src -o shaper_check shaper_check.c -l:libmpfr.so.6 -lgmp -lm */
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <complex.h>
#include <gmp.h>
#include "mpfr.h"
#define R MPFR_RNDN
#define HP 1400
#define M 16384
#define SKIP 3000
static const double FS=705600;
static void zerofreq(mpfr_t o,int i,int m,int prec){mpfr_t p,t;mpfr_inits2(prec,p,t,(mpfr_ptr)0);mpfr_const_pi(p,R);mpfr_mul_ui(t,p,2*i+1,R);mpfr_div_ui(t,t,4*m,R);mpfr_cos(t,t,R);mpfr_mul(t,t,p,R);mpfr_mul_ui(t,t,2*20000,R);mpfr_div_ui(o,t,705600,R);mpfr_clears(p,t,(mpfr_ptr)0);}
static unsigned long long sd;static double rnd(void){sd^=sd<<13;sd^=sd>>7;sd^=sd<<17;return (sd>>11)*0x1p-53;}
static mpfr_t win[M],Y[M];
static double meas(double*frq,int nf){double pw=0;mpfr_t th,c,s0,s1,s2,t,S2;mpfr_inits2(HP,th,c,s0,s1,s2,t,S2,(mpfr_ptr)0);mpfr_set_zero(S2,1);for(int i=0;i<M;i++){mpfr_sqr(t,win[i],R);mpfr_add(S2,S2,t,R);}
  mpfr_t tot;mpfr_init2(tot,HP);mpfr_set_zero(tot,1);for(int f=0;f<nf;f++){mpfr_const_pi(th,R);mpfr_mul_d(th,th,2*frq[f],R);mpfr_div_d(th,th,FS,R);mpfr_cos(c,th,R);mpfr_mul_2ui(c,c,1,R);mpfr_set_zero(s1,1);mpfr_set_zero(s2,1);
    for(int i=0;i<M;i++){mpfr_mul(t,win[i],Y[i],R);mpfr_mul(s0,c,s1,R);mpfr_sub(s0,s0,s2,R);mpfr_add(s0,s0,t,R);mpfr_swap(s2,s1);mpfr_swap(s1,s0);}
    mpfr_sqr(t,s1,R);mpfr_add(tot,tot,t,R);mpfr_sqr(t,s2,R);mpfr_add(tot,tot,t,R);mpfr_mul(t,s1,s2,R);mpfr_mul(t,t,c,R);mpfr_sub(tot,tot,t,R);}
  mpfr_div(tot,tot,S2,R);mpfr_div_ui(tot,tot,nf,R);mpfr_abs(tot,tot,R);mpfr_log10(tot,tot,R);pw=10*mpfr_get_d(tot,R)+10*log10(40000/FS);mpfr_clears(th,c,s0,s1,s2,t,S2,tot,(mpfr_ptr)0);return pw;}
static void run(int order,double r,int P,int casc){int m=order/2;mpfr_t*c1=malloc(m*sizeof*c1),*a1=malloc(m*sizeof*a1),a2,*b,*a,*e,*s,*q1,*q2,*p1,*p2;mpfr_init2(a2,P);mpfr_set_d(a2,r*r,R);
  #define NEW(v,n) v=malloc((n)*sizeof(mpfr_t));for(int i=0;i<(n);i++){mpfr_init2(v[i],P);mpfr_set_zero(v[i],1);}
  int hp=P;for(int i=0;i<m;i++){mpfr_init2(c1[i],hp);mpfr_init2(a1[i],hp);mpfr_t w;mpfr_init2(w,hp+20);zerofreq(w,i,m,hp+20);mpfr_cos(w,w,R);mpfr_mul_si(c1[i],w,-2,R);mpfr_mul_d(a1[i],c1[i],r,R);mpfr_clear(w);}
  NEW(b,order+1)NEW(a,order+1)NEW(e,order+1)NEW(s,order+1)NEW(q1,m)NEW(q2,m)NEW(p1,m)NEW(p2,m)
  mpfr_t t,v,x,xh,y,u,q,w,g;mpfr_inits2(P,t,v,x,u,g,(mpfr_ptr)0);mpfr_inits2(HP,xh,y,q,w,(mpfr_ptr)0);
  for(int z=0;z<2;z++){mpfr_t*d=z?a:b;mpfr_set_ui(d[0],1,R);for(int i=0;i<m;i++)for(int k=2*i+2;k>0;k--){if(k<=2*i+1){mpfr_mul(t,d[k-1],z?a1[i]:c1[i],R);}else{mpfr_mul(t,d[k-1],z?a1[i]:c1[i],R);}
      mpfr_add(d[k],d[k],t,R);if(k>1){if(z){mpfr_mul(t,d[k-2],a2,R);mpfr_add(d[k],d[k],t,R);}else mpfr_add(d[k],d[k],d[k-2],R);}}}
  mpfr_const_pi(w,R);mpfr_mul_ui(w,w,2000,R);mpfr_div_ui(w,w,705600,R);sd=88172645463325252ull;double pk=0,ss=0,ym=0;
  for(int n=0;n<M+SKIP;n++){mpfr_mul_ui(xh,w,n,R);mpfr_cos(xh,xh,R);mpfr_div_2ui(xh,xh,1,R);mpfr_set(x,xh,R);mpfr_set_zero(v,1);
    if(casc)for(int i=0;i<m;i++){/* transposed section states q1 */mpfr_add(v,v,q1[i],R);}else for(int k=0;k<order;k++){mpfr_mul(t,b[k+1],e[k],R);mpfr_add(v,v,t,R);mpfr_mul(t,a[k+1],s[k],R);mpfr_sub(v,v,t,R);}
    mpfr_add(u,x,v,R);mpfr_mul_2ui(y,u,23,R);mpfr_add_d(y,y,rnd()-rnd(),R);mpfr_rint(y,y,R);if(fabs(mpfr_get_d(y,R))/8388608>ym)ym=fabs(mpfr_get_d(y,R))/8388608;mpfr_div_2ui(y,y,23,R);
    mpfr_t en;mpfr_init2(en,P);mpfr_sub(en,y,u,R);
    if(casc){mpfr_t in,o;mpfr_inits2(P,in,o,(mpfr_ptr)0);mpfr_set(in,en,R);for(int i=0;i<m;i++){mpfr_add(o,in,q1[i],R);mpfr_mul(q1[i],c1[i],in,R);mpfr_mul(t,a1[i],o,R);mpfr_sub(q1[i],q1[i],t,R);mpfr_add(q1[i],q1[i],q2[i],R);mpfr_mul(t,a2,o,R);mpfr_sub(q2[i],in,t,R);mpfr_set(in,o,R);}mpfr_clears(in,o,(mpfr_ptr)0);}
    else{for(int k=order-1;k>0;k--){mpfr_swap(e[k],e[k-1]);mpfr_swap(s[k],s[k-1]);}mpfr_set(e[0],en,R);mpfr_add(s[0],en,v,R);}
    mpfr_clear(en);mpfr_sub(q,y,xh,R);double d=fabs(mpfr_get_d(q,R));if(d>pk)pk=d;if(d>4){printf("   order %d, %s, %4d bits: diverges\n",order,casc?"cascade    ":"direct form",P);return;}if(n>=SKIP){mpfr_set(Y[n-SKIP],q,R);ss+=d*d;}}
  double f[]={3000,9000,14000,18000};printf("   order %d, %s, %4d bits: in band %8.1f dBFS; whole error rms %6.1f, peak %6.1f dBFS; largest output %.3f\n",order,casc?"cascade    ":"direct form",P,meas(f,4),10*log10(ss/M),20*log10(pk),ym);fflush(stdout);}
static void theory(int order,double r){int m=order/2;double in=0,all=0,lg=0;long K=1<<20;double f4[]={3000,9000,14000,18000},l4[4];long double s4=0;for(long k=0;k<K;k++){double w=M_PI*(k+.5)/K;double l=0;for(int i=0;i<m;i++){double z=2*M_PI*20000/FS*cos(M_PI*(2*i+1)/(4*m));l+=log(4*fabs(sin((w-z)/2)*sin((w+z)/2)));complex double p=1-r*cexp(I*(z-w)),q=1-r*cexp(I*(-z-w));l-=log(cabs(p)*cabs(q));}
    lg+=l;double g=l/log(10)*10*2;if(w<2*M_PI*20000/FS)in+=pow(10,(g+900)/10);all+=pow(10,g/10);}
  for(int j=0;j<4;j++){double w=2*M_PI*f4[j]/FS,l=0;for(int i=0;i<m;i++){double z=2*M_PI*20000/FS*cos(M_PI*(2*i+1)/(4*m));l+=log(4*fabs(sin((w-z)/2)*sin((w+z)/2)));complex double p=1-r*cexp(I*(z-w)),q=1-r*cexp(I*(-z-w));l-=log(cabs(p)*cabs(q));}s4+=powl(10,(l*20/log(10)+900)/10);}
  printf("   order %d, theory for white TPDF error: whole 0-20 kHz %8.1f dBFS, as sampled at the four frequencies %8.1f; whole error rms %6.1f; mean log|NTF| %.4f dB\n",order,-144.49+10*log10(in/K)-900,-144.49+10*log10((double)s4/4*40000/FS)-900,-144.49+10*log10(all/K),lg/K*8.6859);}
int main(void){mpfr_t b,i0,t,k;mpfr_inits2(HP,b,i0,t,k,(mpfr_ptr)0);/* Kaiser window, own series */
  for(int i=-1;i<M;i++){double u=i<0?0:(2.*i+1)/M-1;if(i>=0){mpfr_init2(win[i],HP);mpfr_init2(Y[i],HP);}mpfr_set_d(b,u,R);mpfr_sqr(b,b,R);mpfr_ui_sub(b,1,b,R);mpfr_mul_ui(b,b,60*60,R);mpfr_set_ui(t,1,R);mpfr_set_ui(k,1,R);for(unsigned j=1;j<2000;j++){mpfr_mul(t,t,b,R);mpfr_div_ui(t,t,j*j,R);mpfr_add(k,k,t,R);if(mpfr_zero_p(t)||mpfr_get_exp(t)<mpfr_get_exp(k)-HP)break;}if(i<0)mpfr_set(i0,k,R);else mpfr_div(win[i],k,i0,R);}
  printf("24-bit output words at 705.6 kHz, 1 kHz tone at -6 dBFS, TPDF; zeros over 0-20 kHz\n");
  int P16[]={53,113,256},P84[]={113,212,256,384,512,768};theory(16,.6);for(int c=0;c<2;c++)for(int i=0;i<3;i++)run(16,.6,P16[i],c);theory(44,.72);for(int c=0;c<2;c++)for(int i=1;i<5;i++)run(44,.72,P84[i],c);theory(84,.72);for(int c=0;c<2;c++)for(int i=0;i<6;i++)run(84,.72,P84[i],c);return 0;}
