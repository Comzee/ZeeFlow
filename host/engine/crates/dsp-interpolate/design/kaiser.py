# SPDX-License-Identifier: MIT
# SOURCE: public | Sautium, HQPlayer Atlas v1 (2026), impulse and spectral readings, https://sautium.net/hqplayer/atlas/ CC BY 4.0
# SOURCE: own | fit the three measured edges and decay of Sautium ASRC (Atlas v1 CC BY 4.0).
import numpy as np
from scipy.optimize import least_squares
from scipy.fft import rfft
t=np.arange(.5,76,1)
f=np.array([21120,21816,23568.7])/44100
def test(v,display=False):
    length,beta,shape=v
    r=np.sqrt(np.maximum(0,1-(t*2/length)**2))
    w=(r>0)*np.i0(beta*r)/np.i0(beta)*(1+shape*(1-r)**2)
    h=np.sinc(t)*w;h/=sum(h)
    g=(1+np.cos(2*np.pi*f[:,None]*t)@h)*.5
    if display:
        n=2**19
        y=np.zeros(n);y[0]=1;y[np.arange(len(t))*2+1]=h/2;y[-np.arange(len(t))*2-1]=h/2
        a=20*np.log10(np.maximum(abs(rfft(y))/2,1e-20))
        print(v,'edge Hz',np.array([np.argmax(a<-i)*88200/n for i in [.1,3,100]]),'image 44,48,88,96',*[round(max(a[int(n/2*(1-20000/s)):]),2) for s in [44100,48000,88200,96000]],'ring',(np.array([max(t[abs(h)>i*2]) for i in [1e-3,1e-5,1e-7]])-1)/44.1)
    return (g-10**(-np.array([.1,3,100])/20))*[1e3,100,1e5]
for l in [124,128,132,136]:
    best=least_squares(lambda b:test([l,b[0],0]),[14])
    test([l,best.x[0],0],True)
    best=least_squares(lambda b:test([l,*b]),[14,0])
    test([l,*best.x],True)
test(least_squares(test,[128,14,0]).x,True)
