# SPDX-License-Identifier: MIT
# SOURCE: public | Sautium, HQPlayer Atlas v1 (2026), impulse and spectral readings, https://sautium.net/hqplayer/atlas/ CC BY 4.0
# SOURCE: own | compare candidate middle interpolators at 8 times with the Kaiser edge. Continuous tap positions and phases for fixed 8x.
import numpy as np
k=np.arange(.5,64);h=np.sinc(k)*np.i0(14.964*np.sqrt(1-(k/64)**2))
f=np.linspace(0,.5,501)
F=(np.arange(4)[:,None]+np.array([-1,1])[:,None,None]*f).reshape(-1,501)
A=.5+.5*(np.cos(2*np.pi*F[:,:,None]*k)@(h/h.sum()))
for n in [20,24,28,32,36]:
 t=np.arange(-2*n,2*n)/4
 m=np.cos(np.pi*F[:,:,None]*t)*np.sinc(t)/4
 r=np.sqrt(1-(2*t/n)**2)
 def response(b):
    a=abs(A*(m@(np.sinh(b*r)/np.sinh(b))))
    a[[0,4]]=0
    im=np.max(a[:,0:228])
    return 20*np.log10([np.linalg.norm(a[:,250]),im, np.max(a[:,0:455])])
 def cost(b):
    z=response(b)
    return np.linalg.norm(z[:2]+[158.1,153.5])+max(z[2]+137,0)
 b=min(np.arange(12,22,0.1),key=cost)
 print(n,b,response(b), 'theorem',np.pi/2*n*(1-0.54),response(np.pi/2*n*(1-0.54)))
n=20
t=np.arange(-2*n,2*n)/4
m=np.cos(np.pi*F[:,:,None]*t)*np.sinc(t)/4
r=np.sqrt(1-(2*t/n)**2)
for b in [15.50,15.52,15.54,15.56,15.58,15.6]:print(b,response(b))
