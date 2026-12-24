// libdsp_run FACTOR FILTSIZE(<=0 auto) KIND(fft|recfft|recfir|reciir) : libDSP 5.0.2's real interpolators, double path.
// "filt": clFilter::InitializeLP only (no zero-stuffing), for the block-error test against exact convolution; also
// writes the designed coefficient spectrum to file argv[4] if given.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
#include "dsp/FFTInterpolator.hh"
#include "dsp/RecInterpolator.hh"
int main(int c,char**v){std::vector<double> x;double b[4096];size_t n;while((n=fread(b,8,4096,stdin))>0)x.insert(x.end(),b,b+n);
 long L=atol(v[1]),fs=atol(v[2]);const char*k=v[3];std::vector<double> y;double o[256];const double*np=0;
 if(!strcmp(k,"filt")){clFilter F;double co=1.0/L;if(fs<=0)F.InitializeLP(co*.95,co*1.05,(double)144.49f,0.75);else{F.Initialize(fs,np);F.DesignLP(&co);}
  if(c>4){std::vector<double> H(1<<20);F.GetCoeffs((stpDCplx)&H[0]);FILE*f=fopen(v[4],"wb");fwrite(&H[0],8,1<<20,f);fclose(f);}
  F.Put(&x[0],(long)x.size());while(F.Get(o,256))y.insert(y.end(),o,o+256);fprintf(stderr,"delay %ld\n",F.GetDelay());}
 else if(!strcmp(k,"fft")){clFFTInterpolator I;I.Initialize(L,fs,np);I.Put(&x[0],(long)x.size());while(I.Get(o,256))y.insert(y.end(),o,o+256);}
 else{clRecInterpolator R;int t=!strcmp(k,"recfft")?0:!strcmp(k,"recfir")?1:2;R.Initialize(L,fs<=0?1024:fs,np,0.0,t);
  for(size_t i=0;i+256<=x.size();i+=256){R.Put(&x[i],256);while(R.Get(o,256))y.insert(y.end(),o,o+256);}}
 fwrite(&y[0],8,y.size(),stdout);return 0;}
