#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""First study: how well can one or two digital biquads follow an analog section up to 20 kHz at 44.1 kHz?
core  = matched-z poles and zeros;  corrector = one more biquad fitted to what is left (|C|^2 = B(phi)/A(phi))."""
import numpy as np, math
E=np.exp
def proto(kind,f0,Q=.7071,G=0.):
    w=2*math.pi*f0; A=10**(G/40); r=np.roots
    if kind=='lp': n,d=[w*w],[1,w/Q,w*w]
    if kind=='hp': n,d=[1,0,0],[1,w/Q,w*w]
    if kind=='bp': n,d=[w/Q,0],[1,w/Q,w*w]
    if kind=='notch': n,d=[1,0,w*w],[1,w/Q,w*w]
    if kind=='peak': n,d=[1,w*A/Q,w*w],[1,w/(A*Q),w*w]
    if kind=='lshelf': n,d=[A,A*math.sqrt(A)/Q*w,A*A*w*w],[A,math.sqrt(A)/Q*w,w*w]
    if kind=='hshelf': n,d=[A*A,A*math.sqrt(A)/Q*w,A*w*w],[1,math.sqrt(A)/Q*w,A*w*w]
    if kind=='lp1': n,d=[w],[1,w]
    if kind=='hp1': n,d=[1,0],[1,w]
    if kind=='riaa': n,d=np.array([318e-6,1]),np.polymul([3180e-6,1],[75e-6,1])
    return np.array(n,float),np.array(d,float)
def ha(n,d,f): s=2j*np.pi*f; return np.polyval(n,s)/np.polyval(d,s)
def bilinear_db(n,d,f0,fs,f):
    K=2*math.pi*f0/math.tan(math.pi*f0/fs); z=E(-2j*np.pi*f/fs); s=K*(1-z)/(1+z)
    return 20*np.log10(abs(np.polyval(n,s)/np.polyval(d,s)))
def core(n,d,fs,cut):
    """matched-z factors as (zeros, poles) in s; those above cut*pi are left to the corrector"""
    T=1/fs; keep=lambda r:[x for x in r if abs(x.imag)*T<cut*math.pi and -x.real*T<30]
    return keep(np.roots(n)),keep(np.roots(d))
def core_mag2(zs,ps,fs,w):
    T=1/fs; z=E(1j*w); m=np.ones_like(w)
    for s in zs: m*=abs(-np.expm1(s*T-1j*w))**2
    for s in ps: m/=abs(-np.expm1(s*T-1j*w))**2
    return m
def fit(phi,R,w0=None,it=30):
    """B/A quadratics in phi, A(0)=1, relative error least squares, reweighted (Sanathanan-Koerner)"""
    A=np.ones_like(phi); wt=np.ones_like(phi) if w0 is None else w0
    b=R[0]
    for _ in range(it):
        s=wt/(R*A)
        M=np.stack([np.ones_like(phi),phi,phi**2,-R*phi,-R*phi**2],1)*s[:,None]
        x,*_=np.linalg.lstsq(M,R*s,rcond=None)
        A=1+x[3]*phi+x[4]*phi**2
    return x[:3],np.array([1,x[3],x[4]])
def ok(p):
    x=np.linspace(0,1,2001); return (p[0]+p[1]*x+p[2]*x*x).min()>0
def matched_db(n,d,fs,f,top=.45,cut=.9,npt=64):
    zs,ps=core(n,d,fs,cut)
    w=np.pi*2*top*(1-np.cos(np.linspace(0,np.pi/2,npt)))   # denser low; from 0
    w=np.maximum(w,1e-6); w=2*np.pi*top*np.sin(np.linspace(1e-4,np.pi/2,npt))
    R=abs(ha(n,d,w*fs/2/np.pi))**2/core_mag2(zs,ps,fs,w)
    phi=np.sin(w/2)**2
    B,A=fit(phi,R)
    g=ok(A) and ok(B)
    W=2*np.pi*f/fs; P=np.sin(W/2)**2
    m=core_mag2(zs,ps,fs,W)*(B[0]+B[1]*P+B[2]*P*P)/(A[0]+A[1]*P+A[2]*P*P)
    return 10*np.log10(abs(m)),g
if __name__=='__main__':
    for fs in (44100,48000,96000):
        f=np.geomspace(10,20000,3000)
        print('fs',fs,' max |error| dB 10 Hz-20 kHz: bilinear | core + corrector fitted up to 0.4535, 0.48, 0.5 of the rate (! = not realisable)')
        for k,f0,Q,G in [('peak',1000,.7,6),('peak',5000,.7,6),('peak',10000,.7,6),('peak',15000,.7,6),('peak',10000,2,6),('peak',15000,2,6),('peak',19000,5,12),('peak',15000,10,-12),
                         ('peak',20000,2,6),('peak',30,2,6),('lshelf',100,.7,6),('hshelf',10000,.7,-4),('hshelf',10000,.7,12),('hshelf',18000,.7,12),('lp',5000,.707,0),('lp',15000,.707,0),('lp',18000,3,0),
                         ('hp',20,.707,0),('hp',10000,.707,0),('bp',10000,2,0),('bp',1000,2,0),('notch',50,30,0),('notch',12000,2,0),('lp1',5000,0,0),('lp1',15000,0,0),('hp1',20,0,0),('hp1',8000,0,0),('riaa',1000,0,0),('peak',30000,1,6),('hshelf',30000,.7,6)]:
            n,d=proto(k,f0,Q or 1,G); H=20*np.log10(abs(ha(n,d,f)))
            use=H>H.max()-80
            eb=max(abs(bilinear_db(n,d,f0,fs,f)-H)[use]) if f0<fs/2 else float('nan')
            r=[]
            for top in (.4535,.48,.5):
                m,g=matched_db(n,d,fs,f,top); r.append('%9.5f%s'%(max(abs(m-H)[use]),' ' if g else '!'))
            print('%7s %6g Q%-5g %5g dB  %8.3f  '%(k,f0,Q,G,eb),*r)
