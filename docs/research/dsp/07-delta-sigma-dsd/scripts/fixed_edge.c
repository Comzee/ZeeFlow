/* SPDX-License-Identifier: MIT */
// Fixed-edge 1-bit code (cells of 24 bits: d ones, then 24-d zeros; 16-path search). The method is wcde/dgmod's; the code is ours.
#include <stdio.h>
#include <stdlib.h>
#include <math.h>
#include <string.h>
#define P 16
#define D 8
#define L 24
#define R 2
static double b1[4],b2[4],a1[4],a2[4];
// Loop filter, written from the definition. y - u = NTF * e with e = y - u - w, and NTF is a cascade of four monic
// second-order sections. Node 0 is e, node k+1 the output of section k: node[k+1] = node[k] + p[k], where p[k] depends on
// past samples only. Summing the sections gives y - u = e + p[0] + ... + p[3], so w is the sum of the p[k].
// z[n][0], z[n][1] hold node n one and two samples back (direct form I, neighbouring sections sharing their histories).
#define NODES 5
typedef struct{double z[NODES][2];}hist;
typedef struct{hist s;double c;unsigned char h[D];}path;
static inline double past(const hist*h,int k){return b1[k]*h->z[k][0]+b2[k]*h->z[k][1]-a1[k]*h->z[k+1][0]-a2[k]*h->z[k+1][1];}
static inline double predict(const hist*h){double t=0;for(int k=0;k<NODES-1;k++)t+=past(h,k);return t;}
static inline void push(hist*h,double err){ // err = e of this sample
 double now[NODES];now[0]=err;for(int k=0;k<NODES-1;k++)now[k+1]=now[k]+past(h,k);
 for(int n=0;n<NODES;n++){h->z[n][1]=h->z[n][0];h->z[n][0]=now[n];}}
int main(int c,char**v){ // coef file on stdin: 4 lines b1 b2 a1 a2; args: nbits amp freqcycles
 long N=atol(v[1]);double A=atof(v[2]);double cyc=atof(v[3]);
 for(int k=0;k<4;k++)if(scanf("%lf %lf %lf %lf",b1+k,b2+k,a1+k,a2+k)!=4)return 1;
 static path p[P],q[P];int np=1;memset(p,0,sizeof p);for(int i=0;i<D;i++)p[0].h[i]=12;
 long cells=N/L;double u[L];double peak=0;
 for(long n=0;n<cells+D;n++){
  for(int i=0;i<L;i++)u[i]=A*sin(2*M_PI*cyc*(double)((n*L+i)%N)/N);
  int nq=0;
  for(int a=0;a<np;a++){
   hist s1=p[a].s;double c1=p[a].c;
   for(int d=0;d<=L-R;d++){
    if(d>=R){hist s2=s1;double c2=c1;
     for(int i=d;i<L;i++){double w=predict(&s2);c2+=w*w;push(&s2,-1-u[i]-w);}
     if(nq<P||c2<q[nq-1].c){int r=nq<P?nq++:P-1;while(r>0&&q[r-1].c>c2){q[r]=q[r-1];r--;}
      q[r].s=s2;q[r].c=c2;memcpy(q[r].h,p[a].h+1,D-1);q[r].h[D-1]=d;}
    }
    double w=predict(&s1);c1+=w*w;push(&s1,1-u[d]-w);
   }
  }
  // commit the oldest cell of the best path; drop paths that disagree
  int o=q[0].h[0];double m=q[0].c;np=0;for(int i=0;i<nq;i++)if(q[i].h[0]==o){p[np]=q[i];p[np++].c-=m;}
  double w=fabs(predict(&p[0].s));if(w>peak)peak=w;
  if(n>=D-1&&n<cells+D-1)putchar(o);
 }
 fprintf(stderr,"peak |w| %.2f\n",peak);return 0;}
