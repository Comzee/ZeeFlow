# SPDX-License-Identifier: MIT
"""Bit weights of a ladder DAC from its analog output: a small square wave placed across each major carry, read by lock-in.
Model: sign-less 24-bit binary ladder, top bits with random relative weight errors sized for a static SINAD in the R26's class; DAC noise 63 nV/rtHz, ADC noise 23 nV/rtHz, 5 V rms full scale."""
import numpy as np
rng=np.random.default_rng(11)
FSpk=5*np.sqrt(2); dens=np.hypot(63e-9,23e-9)
f0=1000.
print("1. standard error of a lock-in reading of a square-wave step (fundamental 2/pi of the step), full scale p-p = %.2f V"%(2*FSpk))
for T in (1,10,60): 
    s=dens*np.sqrt(1/(2*T))*np.sqrt(2)/(2/np.pi)   # sd of a peak amplitude estimate = density*sqrt(1/T), then to step size
    print("   T=%3d s: %.3f uV = %.1f dB re full-scale peak-to-peak"%(T,s*1e6,20*np.log10(s/(2*FSpk))))
bits=24; w=2.0**-np.arange(1,bits+1); err=np.zeros(bits); err[:10]=rng.normal(size=10)*0.00003*np.sqrt(2.0**np.arange(10))
wt=w*(1+err)
def out(code): 
    b=((code[...,None]>>np.arange(bits-1,-1,-1))&1); return (b*wt).sum(-1)
h=1<<9   # +-512 codes about the carry
print("2. simulated reading of the top ten carries, 10 s each (step expected from the code change removed)")
T=10; se=dens*np.sqrt(1/T)/(2/np.pi)/(2*FSpk)
est=[]
for k in range(10):
    c=1<<(bits-1-k); lo,hi=np.array([c-h]),np.array([c+h-1])
    true=(out(hi)-out(lo))[0]-(2*h-1)*2.0**-bits; est.append(true+rng.normal()*se)
# step at carry k: e_k - sum_{j>k} e_j (in absolute weight error, below bit 10 neglected) -> solve upward
A=np.zeros((10,10))
for k in range(10): A[k,k]=1; A[k,k+1:]=-1
e=np.linalg.solve(A,est); tr=wt[:10]-w[:10]
g=np.sum(tr*w[:10])/np.sum(w[:10]**2)
print("   bit  true error (ppm of FS)  found")
for k in range(10): print("   %2d   %12.3f %12.3f"%(k+1,tr[k]*1e6,e[k]*1e6))
print("   largest error of the estimate %.3f ppm of FS (%.1f dB)"%(np.max(abs(e-tr))*1e6,20*np.log10(np.max(abs(e-tr)))))
def sinad(corr):
    n=1<<15; x=np.sin(2*np.pi*211*np.arange(n)/n+.1)*0.999; code=np.clip(np.round((x+1)/2*(2**bits-1)),0,2**bits-1).astype(np.int64)
    b=((code[...,None]>>np.arange(bits-1,-1,-1))&1); y=(b*(wt-corr)).sum(-1)
    B=np.stack([np.sin(2*np.pi*211*np.arange(n)/n),np.cos(2*np.pi*211*np.arange(n)/n),np.ones(n)],1); c,*_=np.linalg.lstsq(B,y,rcond=None); r=y-B@c
    return 20*np.log10(np.hypot(c[0],c[1])/np.sqrt(2)/np.std(r))
corr=np.zeros(bits); corr[:10]=e
print("3. static SINAD of the model ladder %.1f dB; with the found errors known to the player (ideal correction) %.1f dB"%(sinad(0*corr),sinad(corr)))
