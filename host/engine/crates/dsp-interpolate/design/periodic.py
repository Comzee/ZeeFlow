# SPDX-License-Identifier: MIT
# SOURCE: public | Sautium, HQPlayer Atlas v1 (2026), impulse and spectral readings, https://sautium.net/hqplayer/atlas/ CC BY 4.0
# SOURCE: own | interpolation model, see interpolate-notes. Test pulse at phase 3410.
import numpy as np
import scipy.fft as fft
def model(b,r,position,fast,taper=lambda x:np.cos(x*np.pi/2)**2,offset=0):
    n=4*b
    p=(position+offset)%(b*(2 if fast else 1))
    blocks=np.arange(-2,4)
    w=lambda x: taper(np.clip(abs(x)-1,0,1))
    g=w((blocks*b-p)/b)
    coeff=(g+np.roll(g,-1))/2 if not fast else g[(np.arange(len(g))//2)*2+1]
    t=np.arange(-2*b*r,4*b*r)/r-p
    a=np.pi*t/n
    with np.errstate(invalid='ignore',divide='ignore'):
        y=(np.sin(np.pi*t)/np.tan(a)+np.cos(np.pi*t))/n
    y[t==0]=1+1/n
    y[np.abs(t)>=n]=0.
    return t,y*np.repeat(coeff,b*r),coeff
if __name__=='__main__':
 for fast in [True,False]:
    b=4096;r=16
    for p in (1,1024,2048,3410,4095):
        t,y,g=model(b,r,p,fast)
        f=fft.rfftfreq(2**21,1/(44100*r))
        a=20*np.log10(abs(fft.rfft(y,2**21))/r)
        print(fast,p,g.round(3),a[2**16],np.ptp(a[f<20000]),max(a[f>24100]),f[a>-100][-1])
