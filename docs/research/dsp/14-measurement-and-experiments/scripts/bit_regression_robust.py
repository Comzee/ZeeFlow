# SPDX-License-Identifier: MIT
"""Does the bit-weight fit of bit_regression.py survive a real capture? One change at a time from a realistic base case.
Base: errors scaled so that a full-scale 997 Hz tone measures THD -95 dB (the R26's figure), DAC and ADC on separate crystals (offset 37 ppm, wander 1 ns rms over
the record), an unknown start, noise -115 dBFS in 20 kHz, an unknown one-pole output filter. Everything unknown is estimated from the capture.
Method: x and its derivatives (the output filter, as a polynomial in frequency), t^j x' (clock offset and wander), bit waveforms, optionally powers of x (a smooth
static curve; both held near zero by a ridge: weight errors are expected under 0.1 %), all windowed, compared at 20 Hz-20 kHz; the capture is un-warped with the clock found and refitted, four rounds.
'judged' = the weights found on file 1, held, tested on file 2 with only level, filter and clock refitted. Levels: dBFS (full-scale sine), 20 Hz-20 kHz.
'tone' = THD of a full-scale 997 Hz tone if the error found were subtracted from the error built in: what a level-aware shaper could reach."""
import numpy as np
FS=705600; N=1<<18; BITS=24; K=10; F=np.fft.rfftfreq(N,1/FS); t=np.arange(N); u=(t-N/2)/(N/2)
band=(F>20)&(F<20000); w=np.sin(np.pi*(t+.5)/N)**4; ORD=8; TJ=8; W2=np.mean(w**2)
lsb=2.0**-(BITS-1)
def bitwave(c,first,n): cc=c+2**(BITS-1); return np.stack([((cc>>(BITS-1-k))&1)-.5 for k in range(first,first+n)],1)*2.0**-np.arange(first,first+n)
def seg(c,m,K=K): q=(c+2**(BITS-1))>>(BITS-m); a=np.stack([((q>i)-.5)*2.0**(1-m) for i in range(2**m-1)],1); return np.concatenate([a,bitwave(c,m,K-m)],1)
def offset_binary(c): return bitwave(c,0,K)
def seg3(c): return seg(c,3)
def seg4(c): return seg(c,4)
def seg6(c): return seg(c,6)
def signmag(c):
    a=np.abs(c); b=np.stack([(a>>(BITS-2-k))&1 for k in range(K)],1)*2.0**-(np.arange(K)+1.); p=(c>=0)[:,None]; return np.concatenate([b*p,-b*~p],1)
def spread(n,basis,rng):   # relative resistor-like error: sigma falls as 1/sqrt(weight)
    rms=np.max(np.abs(basis),0); return rng.normal(size=n)*np.sqrt(rms.max()/np.maximum(rms,1e-12))
def quant(x): return np.round(x/lsb).astype(np.int64)
def music(rng,kind='noise',peak=.9):
    if kind!='tones': x=np.fft.irfft((rng.normal(size=F.size)+1j*rng.normal(size=F.size))*band,N)
    else:
        f=np.unique(np.round(np.geomspace(60,19000,32)*N/FS)); x=sum(np.cos(2*np.pi*k*t/N+rng.uniform(0,6.283)) for k in f)
    x=x/np.max(np.abs(x))
    if kind=='swept level': x=.55*np.sin(2*np.pi*round(37*N/FS)*t/N+rng.uniform(0,6.283))+.45*x      # noise riding on a slow loud tone: every level is visited often
    return x*peak/np.max(np.abs(x))
def tone_thd(err_of):      # total error of a full-scale tone, 20 kHz, after removing the tone itself
    k=round(997*N/FS); x=.999*np.sin(2*np.pi*k*t/N); E=np.fft.rfft(err_of(x))/N*2; E[k]=0; E[0]=0; return 10*np.log10(np.sum(np.abs(E[band])**2)+1e-40)
def lowpass(y): return np.fft.irfft(np.fft.rfft(y)*(F<60e3),N)
def warp(y,d,T=24):        # y at times n+d(n); y limited to 60 kHz, fs 705.6 kHz: error under -140 dB
    y=lowpass(y); p=t+d; b=np.floor(p).astype(np.int64); fr=p-b; out=np.zeros(N)
    for k in range(-T//2+1,T//2+1): a=k-fr; out+=y[(b+k)%N]*np.sinc(a)*np.i0(12*np.sqrt(np.maximum(0,1-(a/(T/2))**2)))/np.i0(12)
    return out
def D(x,k): return np.fft.irfft(np.fft.rfft(x)*(1j*F/20000)**k*band,N)
Z=lambda v:np.fft.rfft((v.T*w).T,axis=0)[band]
lev=lambda r:10*np.log10(2*np.sum(np.abs(r)**2)/N**2/W2/.5)
def solve(A,y,n0=None,prior=1e-3,sig=0):
    B=np.concatenate([A.real,A.imag]); yy=np.concatenate([y.real,y.imag]); s=np.linalg.norm(B,axis=0)+1e-300
    if n0 is not None and n0<A.shape[1]:       # ridge on the error terms only
        k=A.shape[1]-n0; R=np.zeros((k,A.shape[1])); R[np.arange(k),n0+np.arange(k)]=sig/prior; B=np.concatenate([B,R]); yy=np.concatenate([yy,np.zeros(k)]); s=np.linalg.norm(B,axis=0)+1e-300
    c,*_=np.linalg.lstsq(B/s,yy,rcond=1e-11); return c/s
def coarse(y,x):           # integer start and clock offset from the delay of nine pieces
    em=lambda v:np.fft.irfft(np.fft.rfft(v)*F*(F<20e3),N)   # rising 6 dB/octave: the treble carries the timing
    k0=np.argmax(np.fft.irfft(np.fft.rfft(em(y))*np.conj(np.fft.rfft(em(x))),N)); y=em(y); x=em(x); L=N//16; pos=np.linspace(N//10,N-N//10-L,9).astype(int); d=[]; h=np.hanning(L)
    k0=k0-N if k0>N//2 else k0
    yy=np.roll(y,-k0)
    for p in pos:
        c=np.fft.irfft(np.fft.rfft(yy[p:p+L]*h)*np.conj(np.fft.rfft(x[p:p+L]*h)),L); c=np.roll(c,64)[:129]; i=min(max(int(np.argmax(c)),1),127); a,b,e=c[i-1],c[i],c[i+1]; d.append(i-64+.5*(a-e)/(a-2*b+e))
    d=np.array(d); m=np.abs(d-np.median(d))<40; s,o=np.polyfit((pos+L/2)[m],d[m],1); return k0+o+s*t
def fit(x,y,extra,hold=None,rounds=4):
    dly=coarse(y,x); X=np.stack([D(x,k) for k in range(ORD)],1); x1=D(x,1); Tm=np.stack([x1*u**j for j in range(1,TJ)],1)
    base=np.concatenate([X,Tm],1); A0=Z(base); E=Z(extra) if extra is not None else None
    fix=E@hold if hold is not None else 0; sig=0
    if E is not None and hold is None: sig=10**(-115/20)*N*np.sqrt(W2/4/band.sum())   # noise expected per real component
    for r in range(rounds):
        Y=Z(warp(y,dly)); A=A0 if (E is None or hold is not None) else np.concatenate([A0,E],1)
        if hold is None: c=solve(A,Y,A0.shape[1],sig=sig); res=Y-A@c
        else:                      # the held error scales with the gain found
            c=solve(A,Y); c=solve(A,Y-fix*c[0]); res=Y-fix*c[0]-A@c
        g=c[0]; dly=dly-(np.stack([u**j for j in range(1,TJ)],1)@c[ORD:ORD+TJ-1])/g*FS/(2*np.pi*20000)
    return lev(res),(None if E is None or hold is not None else c[ORD+TJ-1:]/g)
def poly(x): return np.stack([x**k for k in range(2,8)],1)
class Case:
    def __init__(s,build='signmag',size=-95.,smooth=None,dyn=None,cross=None,noise=-115.,ppm=37.,wander=1e-9,start=1234.4,kind='noise',codes='same',seed=5,peak=.9):
        s.__dict__.update({k:v for k,v in locals().items() if k!='s'}); rng=np.random.default_rng(seed); s.f=globals()[build] if build else None
        if s.f is not None:
            n=s.f(quant(np.zeros(4))).shape[1]; ref=s.f(quant(np.linspace(-.99,.99,4096))); s.rel=spread(n,ref,rng)
            s.rel*=10**((size-tone_thd(lambda x:s.f(quant(x))@s.rel))/20)
        s.k=0
        if smooth is not None: s.k=1.; s.k=10**((smooth-tone_thd(s.curve))/20)
        s.g=0
        if dyn is not None: s.g=1.; s.g=10**((dyn-tone_thd(s.glitch))/20)
        s.q=0
        if cross is not None: s.q=1.; s.q=10**((cross-tone_thd(s.inter))/20)
    def err(s,x): c=quant(x); return (s.f(c)@s.rel if s.f is not None else 0)+s.curve(x)+s.glitch(x)+s.inter(x)
    def curve(s,x): return s.k*(x**3+.5*x**2)
    def glitch(s,x): c=quant(x); b=bitwave(c,0,K)*2.0**np.arange(K); d=np.abs(np.diff(b,axis=0,prepend=b[:1])); return s.g*(d@2.0**(-np.arange(K)/2.))   # charge at each switched bit, code independent sign
    def inter(s,x): b=bitwave(quant(x),0,K)*2.0**np.arange(K); return s.q*(b[:,0]*b[:,1]*b[:,2]+.5*b[:,1]*b[:,3])
    def play(s,seed):
        rng=np.random.default_rng(100+seed); x=music(rng,s.kind,s.peak); c=quant(x+(rng.random(N)-rng.random(N))*lsb); v=c*lsb
        if s.f is not None: v=v+s.f(c)@s.rel
        v=v+s.curve(x)+s.glitch(x)+s.inter(x) if (s.k or s.g or s.q) else v
        y=np.fft.irfft(np.fft.rfft(v)/(1+1j*F/120e3),N)
        a=rng.normal(size=6)/(1+np.arange(6))**1.5; wn=sum(a[j]*np.cos(np.pi*(j+1)*t/N) for j in range(6)); wn=wn/np.std(wn)*s.wander*FS
        y=warp(y,-(s.start+s.ppm*1e-6*t+wn)); y=y+rng.normal(size=N)*10**(s.noise/20)*np.sqrt(.5*FS/2/20000)
        if s.codes=='other dither': c=quant(x+np.random.default_rng(900+seed).normal(size=N)*1.5*lsb)
        if s.codes=='one sample off': c=np.roll(c,1)
        return x,c,y
def run(name,case,models):
    x1,c1,y1=case.play(1); x2,c2,y2=case.play(2); l1=fit(x1,y1,None)[0]; out=[]
    for m in models:
        parts=lambda x,c:np.concatenate([poly(x) if p=='curve' else globals()[p](c) for p in m.split('+')],1)
        r,h=fit(x1,y1,parts(x1,c1)); j=fit(x2,y2,parts(x2,c2),hold=h)[0]; out.append("%s %.1f / %.1f, tone %.0f"%(m,r,j,tone_thd(lambda x:case.err(x)-parts(x,quant(x))@h)))
    print("%-58s | linear fit %6.1f | %s"%(name,l1,' | '.join(out)),flush=True)
if __name__=='__main__':
    print("record %.2f s at %d Hz. Each entry: structure fitted, residual on file 1 / judged on file 2, tone after correction (built in: -95 dB unless said)"%(N/FS,FS))
    A=['signmag','offset_binary','seg4','seg6']
    print("\n1. realistic size, each structure fitted to each")
    for b in A: run('built as '+b,Case(build=b),A)
    print("\n1b. the same with noise riding on a loud 37 Hz tone (peak 0.98)")
    for b in A: run('built as '+b,Case(build=b,kind='swept level',peak=.98),A)
    print("\n2. one change at a time, built as sign-magnitude")
    S=['signmag']
    for nm,kw in (('base case',{}),('one clock, no wander, start on a sample',dict(ppm=0,wander=0,start=0)),('offset 200 ppm',dict(ppm=200)),('wander 10 ns rms',dict(wander=1e-8)),('wander 100 ns rms',dict(wander=1e-7)),
        ('noise -125 dBFS (ten plays averaged)',dict(noise=-125)),('noise -105 dBFS',dict(noise=-105)),('noise -95 dBFS (treble-heavy signal, clock jitter)',dict(noise=-95)),
        ('32-tone multitone instead of noise',dict(kind='tones')),('codes one sample off',dict(codes='one sample off')),('signal peak -20 dBFS',dict(peak=.1)),('codes rebuilt with another dither seed',dict(codes='other dither'))): run(nm,Case(**kw),S)
    print("\n3. what kind of error is it? each kind alone at -95 dB, then ladder and curve together; signal of 1b")
    M=['signmag','seg6','curve','signmag+curve']; k=dict(kind='swept level',peak=.98)
    run('ladder only (sign-magnitude)',Case(**k),M); run('ladder only (6-bit segments)',Case(build='seg6',**k),M)
    run('smooth output-stage curve only',Case(build=None,smooth=-95,**k),M); run('curve and ladder, -95 dB each',Case(smooth=-95,**k),M)
    run('dynamic: charge at each switched bit',Case(build=None,dyn=-95,**k),M); run('bits that interact (no superposition)',Case(build=None,cross=-95,**k),M)
