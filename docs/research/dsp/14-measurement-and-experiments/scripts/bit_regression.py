# SPDX-License-Identifier: MIT
"""Bit weights of a ladder by regression: play a known signal, capture the output, and fit the capture on the known bit waveforms.
Synthetic test: 24-bit DAC, errors in the top ten bits, unknown one-pole output filter, DAC and ADC noise, one clock, exact alignment.
Fit on the spectrum, 20 Hz to 20 kHz, the filter as a polynomial in frequency.
Three structures, each fitted to each: (1) one ladder, binary weights. Offset binary and sign-magnitude with one shared ladder have the same
bit waveforms up to the top bit (for a negative code the magnitude bit is 1 - bit), so no capture can tell them apart, and none needs to;
(2) top three bits as seven equal elements (contains 1); (3) separate ladders for positive and negative codes."""
import numpy as np
fs=705600; N=1<<18; bits=24; K=10; F=np.fft.rfftfreq(N,1/fs); m=(F>20)&(F<20000); q=F[m]/20000; ORD=12
def binary(c): u=c+2**(bits-1); return np.stack([((u>>(bits-1-k))&1)-0.5 for k in range(K)],1)*2.0**-np.arange(K)
def segmented(c):
    t=(c+2**(bits-1))>>(bits-3); a=np.stack([(t>i)*0.25-0.125 for i in range(7)],1); return np.concatenate([a,binary(c)[:,3:]],1)
def twoladders(c):
    a=np.abs(c); b=np.stack([(a>>(bits-2-k))&1 for k in range(K)],1)*2.0**-(np.arange(K)+1.); return np.concatenate([b*(c>=0)[:,None],-b*(c<0)[:,None]],1)
FSpk=5*2**.5; dens=np.hypot(63e-9,23e-9); nz=dens*np.sqrt(fs/2)/FSpk
def signal(rng):
    X=(rng.normal(size=F.size)+1j*rng.normal(size=F.size))*m; x=np.fft.irfft(X,N); x*=0.9/np.max(abs(x)); return x,np.round(x*2**(bits-1)).astype(np.int64)
def play(x,basis,rel,rng): return np.fft.irfft(np.fft.rfft(x+basis@rel)/(1+1j*F/120e3),N)+rng.normal(size=N)*nz
S=lambda v:np.fft.rfft(v,axis=0)[m]
level=lambda r:10*np.log10(2*np.sum(np.abs(r)**2)/N**2/0.5)
def ls(A,y): A2=np.concatenate([A.real,A.imag]); sc=np.linalg.norm(A2,axis=0); c,*_=np.linalg.lstsq(A2/sc,np.concatenate([y.real,y.imag]),rcond=1e-11); return c/sc
Pq=np.stack([(1j*q)**k for k in range(ORD)],1)
def fit(x,y,basis):
    X=S(x); Y=S(y); P=X[:,None]*Pq; h=ls(P,Y)
    if basis is None: return level(Y-P@h),None
    B=S(basis)*(Pq@h)[:,None]; A=np.concatenate([P,B],1); c=ls(A,Y); return level(Y-A@c),c[ORD:]
def judge(x,y,basis,w): X=S(x)+S(basis)@w; Y=S(y); P=X[:,None]*Pq; return level(Y-P@ls(P,Y))
print("capture %.2f s, noise signal 20 Hz-20 kHz, peak 0.9 of full scale; levels are band totals 20 Hz-20 kHz"%(N/fs))
print("DAC and ADC noise alone: %.1f dBFS"%(20*np.log10(dens*np.sqrt(20000)/5)))
B={'one binary ladder':binary,'segmented top 3 bits':segmented,'separate +/- ladders':twoladders}
for tn,tb in B.items():
    rng=np.random.default_rng(21); x,c=signal(rng); x2,c2=signal(rng); n=tb(c).shape[1]
    pos={'one binary ladder':np.arange(K),'segmented top 3 bits':np.r_[np.full(7,1),np.arange(3,K)],'separate +/- ladders':np.r_[np.arange(K),np.arange(K)]}[tn]
    rel=rng.normal(size=n)*0.0002*np.sqrt(2.0**pos); y=play(x,tb(c),rel,rng); y2=play(x2,tb(c2),rel,rng)
    print("\nDAC built as: %s. Error left by a linear fit: %.1f dBFS (second file %.1f)"%(tn,fit(x,y,None)[0],fit(x2,y2,None)[0]))
    for nm,b in B.items():
        r,w=fit(x,y,b(c)); print("  fitted as %-22s residual %7.1f dBFS; the same weights on the second file %7.1f dBFS"%(nm,r,judge(x2,y2,b(c2),w)))
        if nm==tn: W=w
    if tn=='one binary ladder':
        g=4.0**-np.arange(K); print("  bit  true error %  found %  (overall gain removed from both)")
        for k in range(K): print("  %3d %12.4f %10.4f"%(k+1,100*(rel[k]-rel@g/g.sum()),100*(W[k]-W@g/g.sum())))
