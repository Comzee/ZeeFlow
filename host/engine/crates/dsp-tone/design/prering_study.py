#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How to limit pre-ringing.  Rule A: a section is either wholly linear or wholly minimum phase.
Rule B: undo the minimum phase only where its time constant is short: theta = window(phase in the quefrency domain).
Printed: magnitude error, the time before the main tap at which the response last exceeds -60/-80/-100 dB of the peak,
and the pre-energy beyond the limit, for windows that are flat to flat*T and fall to zero at T."""
import numpy as np
from matched_proto import proto, core
fs=44100; N=1<<18; w=2*np.pi*np.arange(N//2+1)/N
def section(kind,f0,Q,G):
    n,d=proto(kind,f0,Q,G); z=np.exp(-1j*w); zs,ps=core(n,d,fs,.9)
    num=[1-np.exp(s/fs)*z for s in zs]; den=[1-np.exp(s/fs)*z for s in ps]
    H=np.prod(num,0)/np.prod(den,0); ph=sum(np.angle(x) for x in num)-sum(np.angle(x) for x in den)
    k=np.argmin(abs(w-2*np.pi*20000/fs)) if kind in('hp','peak','lshelf','notch') else 0
    return H/abs(H[k]),ph
def limited(H,ph,T,flat):
    s=np.fft.irfft(1j*ph*(-1),N)                       # odd real sequence
    n=np.minimum(np.arange(N),N-np.arange(N)); t=T*fs
    win=np.where(n<=flat*t,1,np.where(n<t,.5+.5*np.cos(np.pi*(n-flat*t)/max(t-flat*t,1)),0))
    th=-np.fft.rfft(s*win).imag
    return H*np.exp(-1j*th)
def report(tag,H0,H,T):
    h=np.fft.irfft(H,N); pk=np.max(abs(h)); pre=h[:N//2:-1]/pk     # pre[0] = one sample before 0
    last=[(np.nonzero(abs(pre)>10**(-d/20))[0].max()+1)/fs*1e3 if (abs(pre)>10**(-d/20)).any() else 0 for d in (60,80,100)]
    k=int(T*fs); e=10*np.log10(np.sum(pre[k:]**2)+1e-40) if T<1 else float('nan')
    print(f"  {tag:26s} pre-ringing above -60/-80/-100 dB: {last[0]:7.2f} {last[1]:7.2f} {last[2]:7.2f} ms   energy earlier than T: {e:7.1f} dB   max mag. error {np.max(abs(20*np.log10(abs(H[1:-1])/abs(H0[1:-1])))):.1e} dB")
for args in (('peak',50,4,6),('peak',100,2,6),('peak',1000,1,6),('peak',3000,4,-9),('lshelf',105,.7,12),('hp',20,.707,0),('notch',50,10,0)):
    H,ph=section(*args); print(args)
    report('linear (no limit)',H,H*np.exp(-1j*ph),9)
    for T in (.02,.005,.001):
        for flat in (0,.5,.9): report(f'T={T*1e3:g} ms, flat {flat:g}',H,limited(H,ph,T,flat),T)
