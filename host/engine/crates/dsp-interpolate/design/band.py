# SPDX-License-Identifier: MIT
# SOURCE: own | whole output-band check for the middle stage, see interpolate-notes.md "A shorter edge".
# Sautium, HQPlayer Atlas v1 (2026), ASRC, 8x results, https://sautium.net/hqplayer/atlas/ CC BY 4.0.
import numpy as np
k=np.arange(.5,64)
h=np.sinc(k)*np.i0(14.964*np.sqrt(1-(k/64)**2))
f=np.linspace(0,4,8001)
g=(1+np.cos(2*np.pi*f[:,None]*k)@(h/h.sum()))/2
def test(n,betas):
    t=np.arange(2*n)/4
    mat=np.cos(np.pi*f[:,None]*t)*np.sinc(t)/2
    mat[:,0]*=.5
    r=np.sqrt(1-(2*t/n)**2)
    a=abs((mat*g[:,None])@(np.sinh(r[:,None]*betas)/np.sinh(betas)))
    db=lambda x:20*np.log10(np.maximum(1.e-20,x))
    image=f>=1-20/88.2
    return np.array([db(a[image].max(axis=0)),db(a[f>=1-20/96].max(axis=0)),db(np.linalg.norm(a[[1500,2500,3500,4500,5500,6500,7500]],axis=0)),f[image][a[image].argmax(axis=0)]]).T
for n in range(16,41,4):
    b=np.arange(13,21,.02)
    z=test(n,b)
    i=np.argmin(np.linalg.norm(z[:,:3]+[153.5,153.9,158.1],axis=1))
    print(n,round(b[i],4),z[i])
print('20,15.58',test(20,np.array([15.58])))
