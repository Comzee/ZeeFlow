/* SPDX-License-Identifier: MIT */
// raw float64 stdin -> vector, vector -> raw float64 stdout (shared by the drivers)
#pragma once
#include <cstdio>
#include <cstdlib>
#include <vector>
static std::vector<double> rd(){std::vector<double> x;double b[4096];size_t n;while((n=fread(b,8,4096,stdin))>0)x.insert(x.end(),b,b+n);return x;}
static void wr(const std::vector<double>&y){fwrite(y.data(),8,y.size(),stdout);}
