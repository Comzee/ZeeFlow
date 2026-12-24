/* SPDX-License-Identifier: MIT */
/* pw_run FSIN FSOUT QUALITY : PipeWire's native resampler (real resample-native.c, C path) on raw f64 stdin */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <spa/support/log-impl.h>
#include "resample.h"
SPA_LOG_IMPL(logger);
int main(int c,char**v){size_t cap=1<<24,n;double*x=malloc(cap*8);n=fread(x,8,cap,stdin);float*xf=calloc(n+8192,4);for(size_t i=0;i<n;i++)xf[i]=x[i];
 struct resample r;memset(&r,0,sizeof r);r.log=&logger.log;r.channels=1;r.i_rate=atoi(v[1]);r.o_rate=atoi(v[2]);r.quality=atoi(v[3]);if(c>4)r.config.window=atoi(v[4]);
 int e=resample_native_init(&r);if(e<0){fprintf(stderr,"init %d\n",e);return 1;}
 size_t on=(size_t)((double)n*r.o_rate/r.i_rate);float*y=calloc(on+65536,4);size_t ip=0,op=0,nt=n+8192;
 while(op<on&&ip<nt){uint32_t il=SPA_MIN((size_t)1024,nt-ip),ol=65536;if(ol>on+65536-op)ol=on+65536-op;const void*s[1]={xf+ip};void*d[1]={y+op};resample_process(&r,s,&il,d,&ol);if(!il&&!ol)break;ip+=il;op+=ol;}
 fprintf(stderr,"n_taps/delay %u rate %f\n",resample_delay(&r),r.rate);
 for(size_t i=0;i<on&&i<op;i++){double o=y[i];fwrite(&o,8,1,stdout);}return 0;}
