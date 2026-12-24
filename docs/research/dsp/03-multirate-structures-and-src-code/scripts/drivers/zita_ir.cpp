// SPDX-License-Identifier: MIT
// zita_ir FSIN FSOUT HLEN NIN POS : impulse at input POS through zita Resampler (float), raw float64 out.
#include <cstdio>
#include <cstdlib>
#include <vector>
#include <zita-resampler/resampler.h>
int main(int c, char** v){
  unsigned fi=atoi(v[1]), fo=atoi(v[2]), hl=atoi(v[3]); int n=atoi(v[4]); int pos=atoi(v[5]);
  Resampler R; if(R.setup(fi,fo,1,hl)){fprintf(stderr,"setup failed\n");return 1;}
  std::vector<float> x(n,0.f); x[pos]=1.f;
  int olen=(int)((double)n*fo/fi);
  std::vector<float> y(olen,0.f);
  R.inp_count=n; R.inp_data=x.data(); R.out_count=olen; R.out_data=y.data(); R.process();
  std::vector<double> d(y.begin(),y.end());
  fwrite(d.data(),sizeof(double),olen,stdout);
  fprintf(stderr,"inpsize=%d inpdist=%g\n",R.inpsize(),R.inpdist());
  return 0;}
