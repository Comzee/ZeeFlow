#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""(a) phase error of three digital all-passes against the analog one;  (b) round-off of the delta-operator biquad at 20 Hz."""
import numpy as np, math
from numpy import longdouble as L
def ap_analog(f,f0,Q): s=1j*f/f0; return (s*s-s/Q+1)/(s*s+s/Q+1)
def dig(f,fs,p1,p2):   # delta-plane denominators d^2+p1 d+p2
    d=np.exp(2j*np.pi*f/fs)-1; return ((1+p2-p1)*d*d+(2*p2-p1)*d+p2)/(d*d+p1*d+p2)
def blt(f0,Q,fs):
    K=math.tan(math.pi*f0/fs); den=1+K/Q+K*K; return 2*(K/Q+2*K*K)/den, 4*K*K/den
def mz(f0,Q,fs):
    w=2*math.pi*f0/fs; r=np.roots([1,1/Q,1])*w; e=np.expm1(r.astype(complex)); return -(e[0]+e[1]).real,(e[0]*e[1]).real
print("(a) worst phase error, degrees, 10 Hz-20 kHz:  bilinear | bilinear with Q' = Q sin(w)/w | matched-z poles")
for fs in (44100,96000,705600):
    f=np.geomspace(10,20000,4000)
    for f0,Q in ((80,.707),(1000,.707),(1000,3),(3000,1),(8000,.707),(8000,3)):
        w=2*math.pi*f0/fs
        r=[np.degrees(np.max(np.abs(np.angle(dig(f,fs,*c)/ap_analog(f,f0,Q))))) for c in (blt(f0,Q,fs),blt(f0,Q*math.sin(w)/w,fs),mz(f0,Q,fs))]
        print(f"{fs:7d} f0 {f0:5d} Q {Q:5.3f}  "+"  ".join(f"{x:9.4f}" for x in r))
def run(T,x,c):
    b0,b1,b2,a1,a2=[T(v) for v in c]; w1=w2=T(0); y=np.empty(len(x),dtype=T)
    for i,v in enumerate(x):
        v=T(v); o=b0*v+w1; y[i]=o; w1=w1+(b1*v-a1*o+w2); w2=w2+(b2*v-a2*o)
    return y
def df2t(T,x,c):
    b0,b1,b2,a1,a2=c  # delta -> z
    B=[T(b0),T(b1-2*b0),T(b0-b1+b2)]; A=[T(a1-2),T(1-a1+a2)]; s1=s2=T(0); y=np.empty(len(x),dtype=T)
    for i,v in enumerate(x):
        v=T(v); o=B[0]*v+s1; y[i]=o; s1=B[1]*v-A[0]*o+s2; s2=B[2]*v-A[1]*o
    return y
def bell(f0,Q,G,fs):
    w=2*math.pi*f0/fs; A=10**(G/40); e=np.expm1(np.roots([1,1/(A*Q),1]).astype(complex)*w); z=np.expm1(np.roots([1,A/Q,1]).astype(complex)*w)
    a1,a2=-(e[0]+e[1]).real,(e[0]*e[1]).real; b1,b2=-(z[0]+z[1]).real,(z[0]*z[1]).real; g=a2/b2
    return g,g*b1,g*b2,a1,a2
print("\n(b) round-off, dBFS rms over 300k samples, against 80-bit arithmetic with the same coefficients")
rng=np.random.default_rng(1); N=300000
for fs in (44100,768000,49152000):
    for f0,Q,G in ((20,.7071,6),(20,8,12)):
        c=bell(f0,Q,G,fs); t=np.arange(N)/fs
        x=.35*np.sin(2*np.pi*f0*t)+.1*np.sin(2*np.pi*997*t)+.05*rng.standard_normal(N)
        r=[]
        for fn in (run,df2t):
            e=np.array(fn(np.float64,x,c),dtype=L)-fn(L,x,c); r.append(20*np.log10(float(np.sqrt(np.mean(e**2)))+1e-40))
        print(f"fs {fs:9d} bell {f0} Hz Q {Q:6.3f} +{G} dB:  delta {r[0]:7.1f}   ordinary direct form (DF2T) {r[1]:7.1f}")
