// SPDX-License-Identifier: MIT
// ssrc_run FSIN FSOUT LOG2LEN ATT GUARD REAL(f|d) MINPHASE : Shibata's SSRC (real library, C++ API) on raw f64 stdin
#include <cstring>
#include <memory>
#include "shibatch/ssrc.hpp"
#include "io.h"
template<class T> struct In: ssrc::StageOutlet<T>{std::vector<double>x;size_t p=0;bool atEnd()override{return p>=x.size();}
 size_t read(T*o,size_t n)override{size_t k=std::min(n,x.size()-p);for(size_t i=0;i<k;i++)o[i]=(T)x[p++];return k;}};
template<class T> void go(char**v){auto in=std::make_shared<In<T>>();in->x=rd();
 ssrc::SSRC<T> r(in,atol(v[1]),atol(v[2]),atoi(v[3]),atof(v[4]),atof(v[5]),1.0,atoi(v[7])!=0);
 std::vector<double> y;std::vector<T> b(65536);for(;;){size_t n=r.read(b.data(),b.size());if(!n){if(r.atEnd())break;else continue;}y.insert(y.end(),b.begin(),b.begin()+n);}wr(y);}
int main(int c,char**v){if(v[6][0]=='d')go<double>(v);else go<float>(v);}
