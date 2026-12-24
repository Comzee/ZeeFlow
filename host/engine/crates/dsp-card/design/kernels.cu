// SPDX-License-Identifier: MIT
// Time of each kernel alone. Includes the real source, so it measures what ships.  kernels UP DOWN LOG_BLOCK PARTS [BLOCKS]
#include "../card/card.cu"
#include <chrono>
#include <cstdio>
#include <vector>
#include <algorithm>
#include <cmath>
static double now(){return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();}
template<class F> static double best(F f,int reps=15){std::vector<double> t;cudaDeviceSynchronize();for(int i=0;i<reps;i++){double a=now();f();cudaDeviceSynchronize();t.push_back(now()-a);}std::sort(t.begin(),t.end());return t[0]*1e3;}
int main(int argc,char**argv){
  int up=atoi(argv[1]),down=atoi(argv[2]),log=atoi(argv[3]),parts=atoi(argv[4]),blocks=argc>5?atoi(argv[5]):1;
  size_t N=(size_t)1<<log; std::vector<double> h(2*N*up*parts*down,1e-3),f(N),i(2*N),r(2*ROWS);
  for(size_t k=0;k<N/2;k++){f[2*k]=cos(k*1.0);f[2*k+1]=sin(k*1.0);} for(size_t k=0;k<N;k++){i[2*k]=cos(M_PI*k/N);i[2*k+1]=sin(M_PI*k/N);} for(int k=0;k<ROWS;k++){r[2*k]=cos(M_PI*k/ROWS);r[2*k+1]=sin(M_PI*k/ROWS);}
  card_stage s={up,down,log,parts,blocks,h.data(),f.data(),i.data()}; card*c=nullptr; card_chain*ch=nullptr;
  int e=card_open(0,1,&c); e=e?e:card_chain_open(c,&s,1,r.data(),1,1,&ch); if(e){printf("%s\n",card_error_text(e));return 1;}
  Stage&g=ch->stage[0]; cudaStream_t q=c->compute; View v={}; v.up=up;v.down=down;v.log=log;v.parts=parts;v.ring=g.ring;v.spectra=g.spectra;v.forward=g.forward;v.inverse=g.inverse;v.rows=ch->rows;v.seen=g.seen;v.work=ch->work;v.in=ch->in;v.out=ch->out[0];
  auto nb=[&](size_t t){return (int)(((t<<log)+POINTS-1)>>LOG_POINTS);}; bool two=log>LOG_POINTS;
  size_t ins=std::min<size_t>(down*blocks,g.slice),outs=std::min<size_t>(up*blocks,g.slice); double per=1e6/(double)(outs<<log);
  v.log_held=LOG_POINTS;v.count=(int)ins; double fc=two?best([&]{forward_columns<<<nb(ins),THREADS,0,q>>>(v);}):0,fr=best([&]{forward_rows<<<nb(ins),THREADS,0,q>>>(v);});
  v.count=(int)outs; double mr=best([&]{multiply_rows<<<nb(outs),THREADS,0,q>>>(v);}),ic=two?best([&]{inverse_columns<<<nb(outs),THREADS,0,q>>>(v);}):0;
  double all=best([&]{launch(ch,g,0,0,ch->in,ch->out[0]);});
  printf("up %d down %d N 2^%d parts %d x%d | forward %.3f + %.3f ms | multiply_rows %.3f ms (%.3f ns/out) | columns %.3f ms (%.3f ns/out) | cycle %.3f ms = %.3f ns/out\n",up,down,log,parts,blocks,fc,fr,mr,mr*per,ic,ic*per,all,all*1e6/(double)((size_t)up*blocks<<log));
  card_chain_close(ch);card_close(c);return 0;}
