# SPDX-License-Identifier: MIT
"""Windows and FFT readings: ENBW, scalloping, sidelobes, off-bin leakage, noise bias in a harmonic reading."""
import numpy as np
from scipy.signal import windows as w
from scipy.signal.windows import chebwin, kaiser
N=1<<14
W={'rect':w.boxcar(N,False),'Hann':w.hann(N,False),'Blackman-Harris 4':w.blackmanharris(N,False),
   'flat-top (scipy)':w.flattop(N,False),'Kaiser b=20':kaiser(N,20,False),'Kaiser b=28':kaiser(N,28,False),
   'Dolph-Cheb 200 dB':chebwin(N,200,False)}
db=lambda x:20*np.log10(np.maximum(np.abs(x),1e-300))
print("1. windows, N=%d"%N)
print("%-20s %7s %10s %12s %14s %14s"%('window','ENBW','scallop dB','sidelobe dB','leak@20 bins','leak@200 bins'))
n=np.arange(N)
for k,x in W.items():
    enbw=N*np.sum(x**2)/np.sum(x)**2
    sc=db(np.sum(x*np.exp(-1j*np.pi*n/N))/np.sum(x))
    P=np.abs(np.fft.rfft(x,16*N)); P/=P[0]
    i=16   # one bin out: past the flat top of the main lobe
    while P[i+1]<P[i]: i+=1
    sl=db(P[i:].max())
    s=np.exp(2j*np.pi*(1000.5)*n/N); S=np.abs(np.fft.fft(s*x))/np.sum(x)
    print("%-20s %7.3f %10.3f %12.1f %14.1f %14.1f"%(k,enbw,sc,sl,db(S[1021]),db(S[1200])))
print("\n2. displayed floor of white noise (per bin, amplitude-scaled): level in 20 kHz -> bin level, dB")
for fs in (48000,192000,768000):
    for N2 in (2**15,2**17,2**20):
        for nm,e in (('BH4',2.004),('Hann',1.5)):
            print("fs %6d N 2^%2d %-4s floor = band level %+.1f dB ; capture %.2f s"%(fs,np.log2(N2),nm,10*np.log10(fs/N2*e/20000),N2/fs))
print("\n3. noise leaking into a harmonic reading: true harmonic h dB relative to bin noise, power average")
print("   the bin reads the SUM of powers, bias = 10log10(1+10^(-h/10))")
for h in (-6,-3,0,3,6,10,20): print("   harmonic %+3d dB re bin noise -> reads %.2f dB high"%(h,10*np.log10(1+10**(-h/10))))
print("\n4. spread (1 sigma) of a power-averaged noise reading, K independent looks: 4.34/sqrt(K) dB")
for K in (1,16,100,1000,10000): print("   K=%6d  %.3f dB"%(K,4.343/np.sqrt(K)))
rng=np.random.default_rng(1)
for K in (16,100): 
    x=rng.exponential(size=(20000,K)).mean(1); print("   Monte Carlo K=%d: %.3f dB"%(K,np.std(10*np.log10(x))))
