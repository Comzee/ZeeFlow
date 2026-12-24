// SPDX-License-Identifier: MIT
// What the card itself can do: bus speed, rate of 64-bit fused multiply-adds, cost of a launch.   nvcc -O3 probe.cu -o probe
#include <cuda_runtime.h>
#include <cstdio>
#include <chrono>
static double now(){return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();}
__global__ void burn(double*a,int n){double x=a[threadIdx.x],y=x*0.5,z=x*0.25,w=x+1;for(int i=0;i<n;i++){x=fma(x,0.999,y);y=fma(y,0.999,z);z=fma(z,0.999,w);w=fma(w,0.999,x);}if(x+y+z+w==12345.0)a[0]=x;}
__global__ void nop(){}
int main(){
  int n=0; cudaError_t e=cudaGetDeviceCount(&n); printf("count %d err %d\n",n,(int)e); if(e||!n)return 0;
  cudaDeviceProp p; cudaGetDeviceProperties(&p,0); printf("%s cc %d.%d SMs %d L2 %d\n",p.name,p.major,p.minor,p.multiProcessorCount,p.l2CacheSize);
  size_t N=32<<20; void*h; cudaHostAlloc(&h,N,0); double*d; printf("malloc %d\n",(int)cudaMalloc(&d,N)); cudaMemset(d,0,N);
  for(int r=0;r<3;r++){double t=now();cudaMemcpy(d,h,N,cudaMemcpyHostToDevice);cudaDeviceSynchronize();double u=now();cudaMemcpy(h,d,N,cudaMemcpyDeviceToHost);double v=now();printf("up %.2f GB/s down %.2f GB/s\n",N/(u-t)/1e9,N/(v-u)/1e9);}
  int blocks=p.multiProcessorCount*4,it=20000; for(int r=0;r<3;r++){double t=now();burn<<<blocks,256>>>(d,it);cudaDeviceSynchronize();double u=now();printf("FP64 FMA %.1f G/s\n",4.0*it*256*blocks/(u-t)/1e9);}
  double t=now();for(int i=0;i<1000;i++)nop<<<1,1>>>();double m=now();cudaDeviceSynchronize();double u=now();printf("launch %.2f us, with drain %.2f us\n",(m-t)*1e3,(u-t)*1e3);
  t=now();for(int i=0;i<1000;i++){nop<<<1,1>>>();cudaDeviceSynchronize();}u=now();printf("launch+sync %.2f us\n",(u-t)*1e3);
}
