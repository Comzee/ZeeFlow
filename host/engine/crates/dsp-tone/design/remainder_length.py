#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How long must the one filter of curve=exact be? Peaks and shelves at 44.1 kHz with exact poles and zeros; what is missing
becomes a minimum-phase filter of N taps, half a cosine over the last quarter. Printed: largest error in dB, 20 Hz to 20 kHz,
and up to 22.05 kHz."""
import numpy as np
from matched_proto import proto, ha
FS=44100; M=4096; T=1/FS
CASES=[(k,f0,Q,G) for k in ('peak','lshelf','hshelf') for f0 in (1000,5000,10000,15000,19000) for Q in (.7,2,5) for G in (6,-15)]
def parts(k,f0,Q,G,f):
    n,d=proto(k,f0,Q,G); w=2*np.pi*f*T
    core=lambda p:np.prod([abs(np.expm1(r*T-1j*w))/abs(np.expm1(r*T)) for r in np.roots(p)],0)
    return abs(ha(n,d,f)), core(n)/core(d)*abs(ha(n,d,np.array([0.])))
def remainder(case,N):
    want,core=parts(*case,np.arange(M//2+1)*FS/M); c=np.fft.irfft(np.log(want/core),M)
    c[1:M//2]*=2; c[M//2+1:]=0; h=np.fft.irfft(np.exp(np.fft.rfft(c)),M)[:N]
    i=np.arange(N); h=h*(.5+.5*np.cos(np.pi*np.maximum(4*i/N-3,0))); return h/h.sum()
f=np.concatenate([np.geomspace(20,20000,600),np.linspace(20000,FS/2,200)]); E=np.exp(-2j*np.pi*np.outer(f*T,np.arange(384)))
print(' taps   to 20 kHz   to 22.05 kHz')
for N in (0,64,128,192,384):
    a=b=0
    for case in CASES:
        want,core=parts(*case,f); h=remainder(case,N) if N else np.ones(1); e=abs(20*np.log10(core*abs(E[:,:len(h)]@h)/want)); a=max(a,e[:600].max()); b=max(b,e.max())
    print(f'{N:5d}   {a:9.6f}   {b:9.4f}')
