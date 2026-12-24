# SPDX-License-Identifier: MIT
# Fixed-edge 1-bit code (method of wcde/dgmod, own program). Build: gcc -O3 -march=native -o fixed_edge fixed_edge.c -lm; run: python3 fixed_edge.py 17
import numpy as np,subprocess,sys
from numpy.polynomial import legendre
def coefs(fs,hinf,order=8,band=20000.):
    z=np.exp(2j*np.pi*band/fs*legendre.leggauss(order)[0]);z=np.sort_complex(z[z.imag>0])
    def poles(wc):
        k=np.arange(order//2);s=np.tan(wc/2)*np.exp(1j*np.pi*(2*k+1+order)/(2*order));return (1+s)/(1-s)
    def g(wc):
        p=poles(wc);return np.prod(np.abs(-1-z)**2)/np.prod(np.abs(-1-p)**2)
    lo,hi=1e-6,1.
    for _ in range(80):
        m=(lo+hi)/2
        if g(m)<hinf: lo=m
        else: hi=m
    p=poles(lo);return z,p
def run(fs,hinf,amp,N):
    z,p=coefs(fs,hinf)
    inp="".join("%.17g %.17g %.17g %.17g\n"%(-2*a.real,abs(a)**2,-2*b.real,abs(b)**2) for a,b in zip(z,p))
    cyc=round(1000*N/fs)
    r=subprocess.run(["./fixed_edge",str(N),str(amp),str(cyc)],input=inp.encode(),capture_output=True)
    d=np.frombuffer(r.stdout,np.uint8);bits=(np.arange(24)[None,:]<d[:,None]);q=np.where(bits,1.,-1.).ravel()
    print(r.stderr.decode().strip(),"widths",d.min(),d.max())
    for eu,ed in ((0,0),(1e-3,0),(1e-3,-3e-3)):
        dq=q-np.roll(q,1);y=q+2*eu*(dq>0)+2*ed*(dq<0)
        n=len(y);w=np.kaiser(n,28.);Y=np.abs(np.fft.rfft(y*w))**2/(w.sum()/2)**2
        enbw=n*(w**2).sum()/w.sum()**2
        f=np.arange(len(Y))*fs/n;b=lambda c:slice(max(c-14,0),c+15)
        sig=Y[b(cyc)].sum()/enbw;h=[Y[b(k*cyc)].sum()/enbw for k in range(2,6)]
        M=(f>=20)&(f<=20000);M[b(cyc)]=False;M[:15]=False
        T=Y[M].sum()/enbw
        print(f"  E_up {eu:g} E_down {ed:g}: tone {10*np.log10(sig/amp**2):+.4f} dB  noise+dist re 0.5: {10*np.log10(T/.25):.1f} dB  H2-5 re tone {10*np.log10(sum(h)/sig):.1f} dB")
N=24*2**int(sys.argv[1])
for fs,h in ((44100*256,1.07),(44100*512,1.06)):
    for amp in (0.5,0.005): print(fs,h,amp);run(fs,h,amp,N)
