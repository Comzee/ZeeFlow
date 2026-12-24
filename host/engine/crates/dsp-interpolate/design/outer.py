# SPDX-License-Identifier: MIT
# SOURCE: public | Sautium, HQPlayer Atlas v1 (2026), impulse and spectral readings, https://sautium.net/hqplayer/atlas/ CC BY 4.0
# SOURCE: own | estimate short second stage from high image near 7.5 Fs and level test at Fs/4
import numpy as np
from scipy.optimize import minimize_scalar
for n in (6,8,10,12,14,16,18,20):
 t=np.arange(n)-(n-1)/2
 x=np.linspace(.001,.5,500)
 def response(beta):
    h=np.sinc(t)*np.i0(beta*np.sqrt(1-(t*2/n)**2))
    a=20*np.log10(np.maximum(1e-16,abs(1-np.cos(2*np.pi/8*x[:,None]*t)@(h/h.sum()))/2))
    return np.array([a[249],max(a)])
 def score(b):return np.linalg.norm(response(b)+[136.2,125.1])
 best=min([minimize_scalar(score,bounds=(i,i+1),method='bounded') for i in range(24)],key=lambda a:a.fun)
 print(n,best.x,response(best.x))
# SOURCE: own | include first stage attenuation at the half band and extend to 5% higher pitch
n=12;t=np.arange(n)-(n-1)/2
k=np.arange(.5,64)
h=np.sinc(k)*np.i0(14.964*np.sqrt(1-(k/64)**2))
g=np.clip(.5+.5*(np.cos(2*np.pi*x[:,None]*k)@(h/h.sum())),1.e-14,1.)
for b in [12.62,12.65,12.68,12.7,12.72,12.75,12.8]:
 h2=np.sinc(t)*np.i0(b*np.sqrt(1-(t/6)**2))
 a=20*np.log10(np.maximum(1e-16,abs(1-np.cos(2*np.pi/8*x[:,None]*t)@(h2/h2.sum()))*g/2))
 print(b,a[249],max(a),x[np.argmax(a)])
