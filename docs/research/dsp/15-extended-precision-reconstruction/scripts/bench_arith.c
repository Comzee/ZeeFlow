/* SPDX-License-Identifier: MIT */
/* dsp-15: speed and measured error of one FIR dot product in many arithmetics (computed here).
   Data: a Kaiser-like windowed-sinc profile generated in MPFR at 400 bits, 24-bit integer input (and, for the wide float
   kernels, full-width random input).  Reference: MPFR at 2000 bits.
   Build: gcc -O3 -march=x86-64-v3 -madx -ffp-contract=off -I<mpfr>/src -o bench_arith bench_arith.c -l:libmpfr.so.6 -lgmp -lquadmath -lm */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <math.h>
#include <time.h>
#include <immintrin.h>
#include <x86intrin.h>
#include <gmp.h>
#include "mpfr.h"
typedef unsigned long u64; typedef __m256d V; typedef __float128 q128;
static double now(void){struct timespec t;clock_gettime(CLOCK_MONOTONIC,&t);return t.tv_sec+1e-9*t.tv_nsec;}
#define N 4096
static double *h[4], *x[4];              /* expansions, structure of arrays */
static double *xi;                       /* 24-bit integer input as double, |x| < 2^23 */
static int64_t *xs;
static mpfr_t H[N], X[N], ref_int, ref_wide, tmp, acc;

/* ---- error-free transformations on 4 lanes ---- */
#define ADD _mm256_add_pd
#define SUB _mm256_sub_pd
#define MUL _mm256_mul_pd
static inline void two_sum(V a,V b,V*s,V*e){V t=ADD(a,b),v=SUB(t,a);*e=ADD(SUB(a,SUB(t,v)),SUB(b,v));*s=t;}
static inline void quick(V a,V b,V*s,V*e){V t=ADD(a,b);*e=SUB(b,SUB(t,a));*s=t;}
static inline void two_prod(V a,V b,V*p,V*e){V t=MUL(a,b);*e=_mm256_fmsub_pd(a,b,t);*p=t;}

/* branch-free networks of Zhang and Aiken (SC25), as listed by Kouya (arXiv 2603.14926, Alg. 5-14) */
static inline void dd_add(V a0,V a1,V b0,V b1,V*c0,V*c1){V s1,s2,t1,t2;two_sum(a0,b0,&s1,&s2);two_sum(a1,b1,&t1,&t2);
  s2=ADD(s2,t1);quick(s1,s2,&s1,&s2);s2=ADD(s2,t2);quick(s1,s2,c0,c1);}
static inline void dd_mul(V a0,V a1,V b0,V b1,V*c0,V*c1){V p,e;two_prod(a0,b0,&p,&e);e=ADD(e,ADD(MUL(a0,b1),MUL(a1,b0)));quick(p,e,c0,c1);}
static inline void td_add(const V*a,const V*b,V*c){V a1,b1,c1,d1,e1,f1,a2,b2,c2,d2,e2,a3,b3,c3,d3,c4,c5,d5,b6,c6,b7,c7;
  two_sum(a[0],b[0],&a1,&b1);two_sum(a[1],b[1],&c1,&d1);two_sum(a[2],b[2],&e1,&f1);
  quick(a1,c1,&a2,&c2);b2=ADD(b1,f1);two_sum(d1,e1,&d2,&e2);quick(a2,d2,&a3,&d3);two_sum(b2,c2,&b3,&c3);c4=ADD(c3,e2);
  two_sum(c4,d3,&c5,&d5);two_sum(b3,c5,&b6,&c6);quick(a3,b6,&c[0],&b7);c7=ADD(c6,d5);quick(b7,c7,&c[1],&c[2]);}
static inline void td_mul(const V*a,const V*b,V*c){V a0,b0,c0,e0,d0,f0,g0,h0,i0,c1,d1,e1,g1,b2,c2,g2,a3,b3,c3,e3,c4,b5,c5,b6;
  two_prod(a[0],b[0],&a0,&b0);two_prod(a[0],b[1],&c0,&e0);two_prod(a[1],b[0],&d0,&f0);
  g0=MUL(a[0],b[2]);h0=MUL(a[1],b[1]);i0=MUL(a[2],b[0]);two_sum(c0,d0,&c1,&d1);e1=ADD(e0,f0);g1=ADD(g0,i0);
  two_sum(b0,c1,&b2,&c2);g2=ADD(g1,h0);quick(a0,b2,&a3,&b3);c3=ADD(c2,d1);e3=ADD(e1,g2);c4=ADD(c3,e3);
  quick(b3,c4,&b5,&c5);quick(a3,b5,&c[0],&b6);quick(b6,c5,&c[1],&c[2]);}
static inline void qd_add(const V*a,const V*b,V*c){V a1,b1,c1,d1,e1,f1,g1,h1,a2,b2,c2,d2,e2,f2,g2,b3,g3,c3,d3,e3,f3,a4,c4,d4,e4,b5,d5,e5,b6,c6,d6,e6,a7,b7,c7,d7,e8,b8,c8,d9,b10,c10,d10,c11;
  two_sum(a[0],b[0],&a1,&b1);two_sum(a[1],b[1],&c1,&d1);two_sum(a[2],b[2],&e1,&f1);two_sum(a[3],b[3],&g1,&h1);
  quick(a1,c1,&a2,&c2);b2=ADD(b1,h1);two_sum(d1,e1,&d2,&e2);two_sum(f1,g1,&f2,&g2);two_sum(b2,g2,&b3,&g3);
  quick(c2,d2,&c3,&d3);two_sum(e2,f2,&e3,&f3);quick(a2,c3,&a4,&c4);quick(d3,e3,&d4,&e4);two_sum(b3,d4,&b5,&d5);e5=ADD(e4,f3);
  two_sum(b5,c4,&b6,&c6);two_sum(d5,e5,&d6,&e6);quick(a4,b6,&a7,&b7);quick(c6,d6,&c7,&d7);e8=ADD(e6,g3);quick(b7,c7,&b8,&c8);
  d9=ADD(d7,e8);quick(a7,b8,&c[0],&b10);quick(c8,d9,&c10,&d10);quick(b10,c10,&c[1],&c11);quick(c11,d10,&c[2],&c[3]);}
static inline void qd_mul(const V*a,const V*b,V*c){V a0,b0,c0,e0,d0,f0,g0,j0,h0,k0,i0,l0,m0,n0,o0,p0,c1,d1,e1,f1,g1,i1,j1,m1,n1,b2,c2,e2,h2,f2,i2,m2,a3,b3,c3,d3,e3,g3,f3,h3,c4,e4,d4,f4,d5,c6,d6,b7,c7,d7,b8,c8,d8,c9;
  two_prod(a[0],b[0],&a0,&b0);two_prod(a[0],b[1],&c0,&e0);two_prod(a[1],b[0],&d0,&f0);two_prod(a[0],b[2],&g0,&j0);
  two_prod(a[1],b[1],&h0,&k0);two_prod(a[2],b[0],&i0,&l0);m0=MUL(a[0],b[3]);n0=MUL(a[1],b[2]);o0=MUL(a[2],b[1]);p0=MUL(a[3],b[0]);
  two_sum(c0,d0,&c1,&d1);two_sum(e0,f0,&e1,&f1);two_sum(g0,i0,&g1,&i1);j1=ADD(j0,l0);m1=ADD(m0,p0);n1=ADD(n0,o0);
  two_sum(b0,c1,&b2,&c2);two_sum(e1,h0,&e2,&h2);f2=ADD(f1,j1);i2=ADD(i1,k0);m2=ADD(m1,n1);
  quick(a0,b2,&a3,&b3);quick(c2,d1,&c3,&d3);two_sum(e2,g1,&e3,&g3);f3=ADD(f2,m2);h3=ADD(h2,i2);
  two_sum(c3,e3,&c4,&e4);d4=ADD(d3,h3);f4=ADD(f3,g3);d5=ADD(d4,e4);two_sum(c4,d5,&c6,&d6);two_sum(b3,c6,&b7,&c7);
  d7=ADD(d6,f4);quick(a3,b7,&c[0],&b8);two_sum(c7,d7,&c8,&d8);two_sum(b8,c8,&c[1],&c9);quick(c9,d8,&c[2],&c[3]);}

/* ---- kernels: result as a list of doubles to be added exactly ---- */
static int k_f64s(double*o){double s=0;for(int i=0;i<N;i++)s+=h[0][i]*xi[i];o[0]=s;return 1;}
static int k_f64(double*o){V s[4];for(int j=0;j<4;j++)s[j]=_mm256_setzero_pd();
  for(int i=0;i<N;i+=16)for(int j=0;j<4;j++)s[j]=_mm256_fmadd_pd(_mm256_load_pd(h[0]+i+4*j),_mm256_load_pd(xi+i+4*j),s[j]);
  V t=ADD(ADD(s[0],s[1]),ADD(s[2],s[3]));double b[4];_mm256_storeu_pd(b,t);o[0]=(b[0]+b[1])+(b[2]+b[3]);return 1;}
static int k_dot2(double*o){V s[4],c[4];for(int j=0;j<4;j++)s[j]=c[j]=_mm256_setzero_pd();
  for(int i=0;i<N;i+=16)for(int j=0;j<4;j++){V p,e,q;two_prod(_mm256_load_pd(h[0]+i+4*j),_mm256_load_pd(xi+i+4*j),&p,&e);two_sum(s[j],p,&s[j],&q);c[j]=ADD(c[j],ADD(q,e));}
  for(int j=0;j<4;j++){_mm256_storeu_pd(o+4*j,s[j]);_mm256_storeu_pd(o+16+4*j,c[j]);}return 32;}
static int k_dd(double*o){V s[2][2];memset(s,0,sizeof s);
  for(int i=0;i<N;i+=8)for(int j=0;j<2;j++){int k=i+4*j;V p,e;dd_mul(_mm256_load_pd(h[0]+k),_mm256_load_pd(h[1]+k),_mm256_load_pd(x[0]+k),_mm256_load_pd(x[1]+k),&p,&e);dd_add(s[j][0],s[j][1],p,e,&s[j][0],&s[j][1]);}
  for(int j=0;j<2;j++)for(int m=0;m<2;m++)_mm256_storeu_pd(o+8*j+4*m,s[j][m]);return 16;}
#define KX(name,W,mul,add) static int name(double*o){V s[2][W];memset(s,0,sizeof s);for(int i=0;i<N;i+=8)for(int j=0;j<2;j++){int k=i+4*j;V a[W],b[W],p[W],r[W];\
  for(int m=0;m<W;m++){a[m]=_mm256_load_pd(h[m]+k);b[m]=_mm256_load_pd(x[m]+k);}mul(a,b,p);add(s[j],p,r);for(int m=0;m<W;m++)s[j][m]=r[m];}\
  for(int j=0;j<2;j++)for(int m=0;m<W;m++)_mm256_storeu_pd(o+4*(W*j+m),s[j][m]);return 8*W;}
KX(k_td,3,td_mul,td_add) KX(k_qd,4,qd_mul,qd_add)
static long double *hl,*xl; static q128 *hq,*xq;
static int k_x87(double*o){long double s=0;for(int i=0;i<N;i++)s+=hl[i]*xi[i];o[0]=(double)s;o[1]=(double)(s-o[0]);return 2;}
static int k_q(double*o){q128 s=0;for(int i=0;i<N;i++)s+=hq[i]*xq[i];for(int j=0;j<3;j++){o[j]=(double)s;s-=o[j];}return 3;}

/* ---- exact dot product of binary64 vectors: a small superaccumulator (64-bit chunks, 32-bit spacing, after Neal 2015) ---- */
static int64_t SA[70];
static inline void sa_add(double v){uint64_t b;memcpy(&b,&v,8);int e=(b>>52)&2047;if(!e)return;int64_t m=(b&((1ull<<52)-1))|(1ull<<52);
  int lo=e&31,c=e>>5;int64_t l=(int64_t)((uint64_t)m<<lo&0xffffffffull),hi=m>>(32-lo);if((int64_t)b<0){SA[c]-=l;SA[c+1]-=hi;}else{SA[c]+=l;SA[c+1]+=hi;}}
static int k_exact(double*o){memset(SA,0,sizeof SA);for(int i=0;i<N;i++){double p=h[0][i]*xi[i],e=__builtin_fma(h[0][i],xi[i],-p);sa_add(p);sa_add(e);}
  int n=0;for(int c=0;c<68;c++)if(SA[c]){double a=(double)(SA[c]>>32)*4294967296.0,b=(double)(SA[c]&0xffffffffll);int s=32*c-1075;o[n++]=ldexp(a,s);o[n++]=ldexp(b,s);}return n;}

/* ---- integers: 24-bit input times W-limb signed taps (F fraction bits), accumulator W+1 limbs, one MULX/ADCX chain per limb ---- */
static u64 *hi_l;                 /* taps, W limbs, two's complement */
#define FIX1(name,W) static u64 R##name[W+1];static int name(double*o){(void)o;u64 a[W+1];memset(a,0,sizeof a);\
  for(int i=0;i<N;i++){const u64*c=hi_l+(size_t)i*W;int64_t s=xs[i];u64 m=s<0?-s:s;u64 sg=(int64_t)c[W-1]>>63;u64 p[W+1],cy=0;\
   for(int j=0;j<W;j++){unsigned __int128 t=(unsigned __int128)c[j]*m+cy;p[j]=(u64)t;cy=t>>64;}p[W]=cy-(sg&m);\
   unsigned char k=0;if(s<0){for(int j=0;j<=W;j++)k=_subborrow_u64(k,a[j],p[j],(unsigned long long*)&a[j]);}else for(int j=0;j<=W;j++)k=_addcarry_u64(k,a[j],p[j],(unsigned long long*)&a[j]);}\
  memcpy(R##name,a,sizeof a);return 0;}
FIX1(fix2,2) FIX1(fix3,3) FIX1(fix4,4)

/* full-width inputs: WxW-limb products with GMP's assembly basecase (mpn_mul_n), sign-magnitude, 2W+1-limb accumulator */
static u64 *hm,*xm; static signed char *sgn;
#define FIXW(name,W) static u64 R##name[2*W+1];static int name(double*o){(void)o;u64 P[2*W+1],Q[2*W+1],p[2*W];memset(P,0,sizeof P);memset(Q,0,sizeof Q);\
  for(int i=0;i<N;i++){mpn_mul_n(p,hm+(size_t)i*W,xm+(size_t)i*W,W);u64*d=sgn[i]?Q:P;d[2*W]+=mpn_add_n(d,d,p,2*W);}\
  if(mpn_cmp(P,Q,2*W+1)>=0)mpn_sub_n(R##name,P,Q,2*W+1);else mpn_sub_n(R##name,Q,P,2*W+1);return 0;}
FIXW(wide2,2) FIXW(wide3,3) FIXW(wide4,4)

/* ---- exact integers in binary64: taps cut into 21-bit signed digits, one ordinary FMA dot product per digit ---- */
#define DIG 8
static double *dg[DIG];
static int k_digits(double*o){for(int d=0;d<DIG;d++){V s[4];for(int j=0;j<4;j++)s[j]=_mm256_setzero_pd();const double*c=dg[d];
  for(int i=0;i<N;i+=16)for(int j=0;j<4;j++)s[j]=_mm256_fmadd_pd(_mm256_load_pd(c+i+4*j),_mm256_load_pd(xi+i+4*j),s[j]);
  double b[4];for(int g=0;g<2;g++){_mm256_storeu_pd(b,ADD(s[2*g],s[2*g+1]));o[d+DIG*g]=(b[0]+b[1])+(b[2]+b[3]);}}return 2*DIG;}   /* two partial sums per digit, so each stays under 2^53 */

static mpfr_t Hp[N],Xp[N],sp,pp;
static int k_mpfr(double*o){(void)o;mpfr_set_zero(sp,1);for(int i=0;i<N;i++){mpfr_mul(pp,Hp[i],Xp[i],MPFR_RNDN);mpfr_add(sp,sp,pp,MPFR_RNDN);}return 0;}

static double sink;
static double timeit(int(*f)(double*)){double o[300];double best=1e9;long r=1;for(;;){double t=now();for(long i=0;i<r;i++){f(o);sink+=o[0];}t=now()-t;if(t>.02)break;r*=2;}
  for(int k=0;k<7;k++){double t=now();for(long i=0;i<r;i++){f(o);sink+=o[0];}t=(now()-t)/r;if(t<best)best=t;}return best/N*1e9;}
static double derr(mpfr_t v,mpfr_t ref){mpfr_sub(tmp,v,ref,MPFR_RNDN);if(mpfr_zero_p(tmp))return -INFINITY;mpfr_div(tmp,tmp,ref,MPFR_RNDN);mpfr_abs(tmp,tmp,MPFR_RNDN);mpfr_log10(tmp,tmp,MPFR_RNDN);return 20*mpfr_get_d(tmp,MPFR_RNDN);}
static double base;
static void show(const char*n,int(*f)(double*),mpfr_t ref){double o[300];int k=f(o);mpfr_set_zero(acc,1);for(int i=0;i<k;i++)mpfr_add_d(acc,acc,o[i],MPFR_RNDN);
  double e=derr(acc,ref),t=timeit(f);if(!base)base=t;printf("%-62s %8.3f ns  %6.1fx   %8.1f\n",n,t,t/base,e);fflush(stdout);}
static void showfix(const char*n,int(*f)(double*),u64*R,int limbs,int frac,mpfr_t ref,int mag){double o[4];f(o);mpz_t z;mpz_init(z);
  if(!mag&&(int64_t)R[limbs-1]<0){u64 T[16];mpn_neg(T,R,limbs);mpz_import(z,limbs,-1,8,0,0,T);mpz_neg(z,z);}else mpz_import(z,limbs,-1,8,0,0,R);
  mpfr_set_z(acc,z,MPFR_RNDN);mpfr_mul_2si(acc,acc,-frac,MPFR_RNDN);if(mag)mpfr_copysign(acc,acc,ref,MPFR_RNDN);
  double e=derr(acc,ref),t=timeit(f);printf("%-62s %8.3f ns  %6.1fx   %8.1f\n",n,t,t/base,e);fflush(stdout);mpz_clear(z);}
static void *al(size_t b){void*p=aligned_alloc(64,(b+63)&~63ull);memset(p,0,b);return p;}
static void split(mpfr_t v,double**d,int i){mpfr_set(tmp,v,MPFR_RNDN);for(int m=0;m<4;m++){d[m][i]=mpfr_get_d(tmp,MPFR_RNDN);mpfr_sub_d(tmp,tmp,d[m][i],MPFR_RNDN);}}
static void setfix(int W){int F=64*W-2;mpz_t z;mpz_init(z);memset(hi_l,0,N*4*8);for(int i=0;i<N;i++){mpfr_mul_2si(tmp,H[i],F,MPFR_RNDN);mpfr_get_z(z,tmp,MPFR_RNDN);
  u64 b[8]={0};size_t c=0;int s=mpz_sgn(z);mpz_abs(z,z);mpz_export(b,&c,-1,8,0,0,z);if(s<0)mpn_neg(b,b,W);memcpy(hi_l+(size_t)i*W,b,8*W);}mpz_clear(z);}
static void setwide(int W){int F=64*W-1;mpz_t z;mpz_init(z);for(int i=0;i<N;i++){int s=0;for(int k=0;k<2;k++){mpfr_mul_2si(tmp,k?X[i]:H[i],F,MPFR_RNDN);mpfr_get_z(z,tmp,MPFR_RNDN);
  s^=mpz_sgn(z)<0;mpz_abs(z,z);u64 b[8]={0};size_t c=0;mpz_export(b,&c,-1,8,0,0,z);memcpy((k?xm:hm)+(size_t)i*W,b,8*W);}sgn[i]=s;}mpz_clear(z);}
int main(void){
  mpfr_set_default_prec(2000);mpfr_inits(ref_int,ref_wide,tmp,acc,(mpfr_ptr)0);mpfr_t t,pi;mpfr_inits2(400,t,pi,(mpfr_ptr)0);mpfr_const_pi(pi,MPFR_RNDN);
  for(int m=0;m<4;m++){h[m]=al(N*8);x[m]=al(N*8);}for(int d=0;d<DIG;d++)dg[d]=al(N*8);
  xi=al(N*8);xs=al(N*8);hl=al(N*16);xl=al(N*16);hq=al(N*16);xq=al(N*16);hi_l=al(N*32);hm=al(N*32);xm=al(N*32);sgn=al(N);
  gmp_randstate_t rs;gmp_randinit_default(rs);gmp_randseed_ui(rs,17);srand(17);
  mpfr_set_zero(ref_int,1);mpfr_set_zero(ref_wide,1);
  for(int i=0;i<N;i++){mpfr_init2(H[i],400);mpfr_init2(X[i],400);
    double u=(i+.5)-N/2.;                                     /* sinc at the half-sample phase, times (1-(u/c)^2)^40 */
    mpfr_set_d(t,u,MPFR_RNDN);mpfr_mul(t,t,pi,MPFR_RNDN);mpfr_ui_div(H[i],1,t,MPFR_RNDN);if(((int)floor(u))&1)mpfr_neg(H[i],H[i],MPFR_RNDN);
    double r=u/(N/2.);mpfr_set_d(t,r,MPFR_RNDN);mpfr_sqr(t,t,MPFR_RNDN);mpfr_ui_sub(t,1,t,MPFR_RNDN);mpfr_pow_ui(t,t,40,MPFR_RNDN);mpfr_mul(H[i],H[i],t,MPFR_RNDN);
    xs[i]=(int64_t)((((u64)rand()<<16)^rand())&0xffffff)-(1<<23);xi[i]=xs[i];
    mpfr_urandomb(X[i],rs);mpfr_mul_2ui(X[i],X[i],1,MPFR_RNDN);mpfr_sub_ui(X[i],X[i],1,MPFR_RNDN);
    mpfr_mul_si(tmp,H[i],xs[i],MPFR_RNDN);mpfr_add(ref_int,ref_int,tmp,MPFR_RNDN);mpfr_mul(tmp,H[i],X[i],MPFR_RNDN);mpfr_add(ref_wide,ref_wide,tmp,MPFR_RNDN);
    split(H[i],h,i);split(X[i],x,i);hl[i]=mpfr_get_ld(H[i],MPFR_RNDN);
    hq[i]=(q128)h[0][i]+h[1][i]+h[2][i];xq[i]=(q128)x[0][i]+x[1][i]+x[2][i];}
  printf("%d-tap dot product, one core; error relative to the exact result of the unrounded taps (dB)\n",N);
  printf("%-62s %11s  %7s   %8s\n","kernel","per tap","ratio","error dB");
  show("binary64, AVX2 FMA, 16 lanes (24-bit input)",k_f64,ref_int);
  show("binary64, scalar, index order",k_f64s,ref_int);
  show("Dot2 (Ogita-Rump-Oishi), AVX2, 16 lanes, binary64 taps",k_dot2,ref_int);
  show("exact superaccumulator (scalar), binary64 taps",k_exact,ref_int);
  show("x87 80-bit taps and accumulator, scalar",k_x87,ref_int);
  show("double-double, AVX2, 8 lanes",k_dd,ref_wide);
  show("triple-double, branch-free, AVX2, 8 lanes",k_td,ref_wide);
  show("quad-double, branch-free, AVX2, 8 lanes",k_qd,ref_wide);
  show("binary128 (__float128, software)",k_q,ref_wide);
  int pr[]={53,113,165,169,212,256};for(int k=0;k<6;k++){int p=pr[k];mpfr_inits2(p,sp,pp,(mpfr_ptr)0);for(int i=0;i<N;i++){mpfr_init2(Hp[i],p);mpfr_init2(Xp[i],p);mpfr_set(Hp[i],H[i],MPFR_RNDN);mpfr_set(Xp[i],X[i],MPFR_RNDN);}
    k_mpfr(0);double e=derr(sp,ref_wide),tt;double o[2];(void)o;tt=timeit(k_mpfr);char b[80];sprintf(b,"MPFR %d-bit, mpfr_mul + mpfr_add",p);printf("%-62s %8.3f ns  %6.1fx   %8.1f\n",b,tt,tt/base,e);fflush(stdout);
    for(int i=0;i<N;i++)mpfr_clears(Hp[i],Xp[i],(mpfr_ptr)0);mpfr_clears(sp,pp,(mpfr_ptr)0);}
  setfix(2);showfix("integer: 24-bit input x Q126 taps (2 limbs), exact sum",fix2,Rfix2,3,126,ref_int,0);
  setfix(3);showfix("integer: 24-bit input x Q190 taps (3 limbs), exact sum",fix3,Rfix3,4,190,ref_int,0);
  setfix(4);showfix("integer: 24-bit input x Q254 taps (4 limbs), exact sum",fix4,Rfix4,5,254,ref_int,0);
  setwide(2);showfix("integer: Q127 x Q127, mpn_mul_n, exact sum",wide2,Rwide2,5,254,ref_wide,1);
  setwide(3);showfix("integer: Q191 x Q191, mpn_mul_n, exact sum",wide3,Rwide3,7,382,ref_wide,1);
  setwide(4);showfix("integer: Q255 x Q255, mpn_mul_n, exact sum",wide4,Rwide4,9,510,ref_wide,1);
  /* 21-bit digits: taps to Q168 = 8 signed digits; |x|<2^23, |digit|<=2^20 -> column bound checked */
  {mpz_t z,q,r2,is,ip;mpz_inits(z,q,r2,is,ip,(mpz_ptr)0);double col[2*DIG]={0};for(int i=0;i<N;i++){mpfr_mul_2si(tmp,H[i],168,MPFR_RNDN);mpfr_get_z(z,tmp,MPFR_RNDN);mpz_mul_si(ip,z,xs[i]);mpz_add(is,is,ip);
     for(int d=0;d<DIG;d++){long v;if(d<DIG-1){mpz_fdiv_r_2exp(r2,z,21);v=mpz_get_si(r2);if(v>=1<<20)v-=1<<21;mpz_sub_ui(z,z,v>=0?v:0);if(v<0)mpz_add_ui(z,z,-v);mpz_fdiv_q_2exp(z,z,21);}else v=mpz_get_si(z);dg[d][i]=v;col[d+DIG*((i&15)>=8)]+=fabs((double)v);}}
   double mx=0;for(int d=0;d<2*DIG;d++)if(col[d]>mx)mx=col[d];
   double o[2*DIG];k_digits(o);mpfr_set_zero(acc,1);for(int d=0;d<2*DIG;d++){mpfr_set_d(tmp,o[d],MPFR_RNDN);mpfr_mul_2si(tmp,tmp,21*(d%DIG)-168,MPFR_RNDN);mpfr_add(acc,acc,tmp,MPFR_RNDN);}
   double e=derr(acc,ref_int),tt=timeit(k_digits);printf("%-62s %8.3f ns  %6.1fx   %8.1f\n","exact digits in binary64: 24-bit input x Q168 taps (8 x 21 bits)",tt,tt/base,e);
   printf("   column bound: 2^23 * max column sum = 2^%.2f (must stay under 2^53)\n",23+log2(mx));mpfr_mul_2si(tmp,acc,168,MPFR_RNDN);printf("   digits recombined against a GMP integer sum of the same Q168 taps: %s\n",mpfr_integer_p(tmp)&&mpfr_cmp_z(tmp,is)==0?"identical":"DIFFERENT");mpz_clears(z,q,r2,is,ip,(mpz_ptr)0);}
  fprintf(stderr,"%g\n",sink);return 0;}
