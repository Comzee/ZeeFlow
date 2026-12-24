# SPDX-License-Identifier: MIT
"""What limits a null test: gain, delay, clock drift, jitter, noise, filter difference; and a test of the alignment method."""
import numpy as np
db=lambda r:20*np.log10(r)
print("1. residual of a sine, dB re signal")
for g in (0.1,0.01,0.001,0.0001): print("   gain error %.4f dB  -> %.1f"%(g,db(10**(g/20)-1)))
for t in (1e-6,1e-7,1e-9,1e-10,1e-11):
    print("   delay error %8.2g s -> %s"%(t,"  ".join("%dk: %.1f"%(f/1000,db(2*np.pi*f*t)) for f in (1000,10000,20000))))
print("2. clock drift with no correction, residual at 10 kHz after T seconds (delay error ppm*T/2 about the middle)")
for p in (0.01,0.1,1,10): print("   %5.2f ppm: "%p+"  ".join("T=%ds %.1f"%(T,db(min(2,2*np.pi*1e4*p*1e-6*T/2))) for T in (1,10,60)))
print("3. noise floor of the difference of two captures of a 116.4 dB DAC (upper bound of its noise) through a Cosmos-class ADC")
dac=5/10**(116.4/20);adc=5.3/10**(124/20); one=np.hypot(dac,adc)
print("   one capture %.1f dBFS, difference of two %.1f dBFS (20 kHz), music at -20 dBFS rms: null no better than %.1f dB re music"%(db(one/5),db(one*2**.5/5),db(one*2**.5/5)+20))
for M in (1,4,16,64): print("   averaging %2d aligned captures of each: %.1f dBFS"%(M,db(one*2**.5/5)-10*np.log10(M)))
# 4 alignment test: music-like signal, unknown gain, delay, drift, added noise
rng=np.random.default_rng(5); fs=48000; N=1<<19
F=np.fft.rfftfreq(N,1/fs); shape=1/np.sqrt(np.maximum(F,30)); shape[F>19000]=0
def resamp(X,delay,ppm,order=6):  # x((1+ppm)t+delay): the delay exactly in the frequency domain, the drift as a Taylor series about it
    Y=X*np.exp(2j*np.pi*F*delay); t=(np.arange(N)-N/2)/fs; e=ppm*1e-6*t; y=np.zeros(N); c=np.ones(N)
    for k in range(order+1): y+=np.fft.irfft(Y*(2j*np.pi*F)**k,N)*c; c=c*e/(k+1)
    return y
X=np.fft.rfft(rng.normal(size=N))*shape; X/=np.std(np.fft.irfft(X,N))
ref=np.fft.irfft(X,N)*0.1; X=X*0.1
sig=1.0; nz=10**(-114/20)*sig*0.7071
cmpr=resamp(X,2.3e-6,0.35,10)*10**(-0.37/20)+rng.normal(size=N)*nz
ref_m=ref+rng.normal(size=N)*nz
mid=slice(N//16,-N//16)
def fit(y,r):  # least squares for gain, delay and drift by Gauss-Newton on r's derivative
    R=np.fft.rfft(r); g,d,p=1.,0.,0.
    t=(np.arange(N)-N/2)/fs
    for _ in range(8):
        m=resamp(R,d,p); dm=np.fft.irfft(np.fft.rfft(m)*2j*np.pi*F*(F<19500),N)
        A=np.stack([m[mid],dm[mid]*g,dm[mid]*g*t[mid]*1e-6],1); c,*_=np.linalg.lstsq(A,y[mid],rcond=None)
        g=c[0]; d+=c[1]; p+=c[2]
    return g,d,p,resamp(R,d,p)*g
g,d,p,m=fit(cmpr,ref_m)
rms=lambda v:np.sqrt(np.mean(v[mid]**2))
print("4. alignment test (synthetic, 10.9 s): true gain -0.3700 dB, delay 2.300 us, drift 0.350 ppm")
print("   found gain %.5f dB, delay %.5f us, drift %.5f ppm"%(db(g),d*1e6,p))
print("   null before %.1f dB, after %.1f dB re the signal; noise alone allows %.1f dB"%(db(rms(cmpr-ref_m)/rms(ref)),db(rms(cmpr-m)/rms(ref)),db(nz*2**.5/rms(ref))))
