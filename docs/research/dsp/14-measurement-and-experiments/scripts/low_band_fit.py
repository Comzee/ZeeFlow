# SPDX-License-Identifier: MIT
"""A5 on a DAC that has both a static ladder error (-95 dB at 997 Hz) and a dynamic treble error (cube of the step between samples, sized -55 dB at 20 kHz,
705.6k). Uses bit_regression_robust.py. Two files: noise to 20 kHz and noise to 2 kHz, each riding on a loud 37 Hz tone. Then the steps found at the middle, the
quarter and the eighth points of the range, against the true ones, in ppm of full scale peak to peak. Noise -103 dBFS (R26 through a first-version Volt 1)."""
import os,sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import numpy as np, bit_regression_robust as b
top=[20000.]
def music(rng,kind='noise',peak=.9):
    m=(b.F>20)&(b.F<top[0]); x=np.fft.irfft((rng.normal(size=b.F.size)+1j*rng.normal(size=b.F.size))*m,b.N); x/=np.max(np.abs(x))
    x=.55*np.sin(2*np.pi*round(37*b.N/b.FS)*b.t/b.N+rng.uniform(0,6.283))+.45*x; return x*peak/np.max(np.abs(x))
b.music=music
cube=lambda x:np.diff(x,prepend=x[-1])**3
k=round(20000*b.N/b.FS); s=.999*np.sin(2*np.pi*k*b.t/b.N); e=np.abs(np.fft.rfft(cube(s)))/b.N*2; G=10**(-55/20)/e[k]     # at 705.6k the cube of a 20 kHz tone falls on 20 kHz and above the band
class C(b.Case):
    def glitch(s,x): return s.dy*G*cube(x)
def steps(basis,w):        # jump of the found error at a level, beyond the slope: from two codes below to one above, so that either sign convention crosses
    out=[]
    for v in (0,.5,-.5,.25,-.25,.75,-.75): c=np.array([v*2**23-2,v*2**23+1]).astype(np.int64); q=basis(c); out.append((q[1]-q[0])@w*1e6/2)
    return np.array(out)
for build in ('signmag','offset_binary','seg4'):
    f=getattr(b,build); print("\nDAC built as "+build)
    for noise in (-103,):
        for dy in (0,1):
            r=[]
            for band in (20000.,2000.):
                top[0]=band; c=C(build=build,kind='swept level',peak=.98,noise=noise); c.dy=dy; c.g=1 if dy else 0
                x,co,y=c.play(1); l=b.fit(x,y,None)[0]; res,w=b.fit(x,y,f(co)); r.append((l,res,w))
            print("  noise %d, treble error %s: to 20 kHz linear %.1f, fitted %.1f | to 2 kHz linear %.1f, fitted %.1f"%(noise,'yes' if dy else 'no ',r[0][0],r[0][1],r[1][0],r[1][1]))
            if dy: print("     steps ppm at 0, +1/2, -1/2, +1/4, -1/4, +3/4, -3/4: true  %s\n%50s found %s (2 kHz file)"%(np.round(steps(f,c.rel),1),'',np.round(steps(f,r[1][2]),1)),flush=True)
