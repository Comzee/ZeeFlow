# SPDX-License-Identifier: MIT
"""Find the poles for quiet music by running the code itself, dither on. Needs numpy, scipy and the bench:

cargo build --release -p dsp-dsd-follow --example fit_bench; export BENCH=<target>/release/examples/fit_bench
python3 fit.py NAME dither reach seconds start.json out.json
  reach : modulation up to which a slowly growing steady level and a growing 997 Hz tone must not overload this one loop
The notches stay where the published curve has them (masks.py). The score is the excess over that curve at 48 frequencies, and over the
published noise from 20 Hz to 20 kHz, in silence and under a tone of -60 dBFS."""
import sys,json,time
from ql import *; from masks import *
from scipy.optimize import minimize
# SOURCE: common | Nelder-Mead search (scipy)
# SOURCE: own | the score and its allowances: docs/dsp/dsd-follow-notes.md "The shapes"
HZ=ANGLE*RATE/2/np.pi
flip=lambda v:(1-v)/(1+v)                                              # plane of the bilinear transform: size is frequency, angle is damping
def pack(p):
    p=np.asarray(p,complex); c=sorted([v for v in p if v.imag>1e-9],key=lambda v:-abs(v)); r=[v.real for v in p if abs(v.imag)<=1e-9]; assert len(r)==1
    return np.array([w for v in c for w in (np.log(abs(flip(v))),np.log(np.pi/2-abs(np.angle(flip(v)))))]+[np.log(flip(r[0]))])
def poles(q):
    c=[np.exp(q[2*i])*np.exp(1j*(np.pi/2-np.exp(q[2*i+1]))) for i in range(len(q)//2)]
    return np.array([flip(v) for v in [w for v in c for w in (v,v.conjugate())]+[np.exp(q[-1])]])
def reach(b,th,p,d,start,rate=6e-7): return min(float(b.ask('ramp',RATE,(d,d),th,p,[1],f,start,rate,1)[0]) for f in (0,997))
def score(b,name,p,d,want):
    """score, poles as the code gets them, distance from the published curve, noise in silence and at -60 dBFS, reach"""
    _,th,(silence,tone),curve=TARGET[name]; Z=zpoly(th); P=np.real(np.poly(p)); a=gains(P,Z)
    if abs(p).max()>=.9995 or not np.isfinite(a).any(): return (1e4,)
    p=np.roots(normalise(P,Z)); r=b.ask('noise',RATE,(d,d),th,p,[1],0,0,0,0,0,20,17,1,*HZ)
    if r[1]>0: return (5e3-1e3*msa(a.min()),)
    e=r[2:]-curve; w=e*np.where(ANGLE<.06,.5,1)                        # notches are deep and narrow: half weight there
    w=w[HZ<1.6e6]                                                      # beyond that the pattern of the bits decides, not the filter
    up,down=np.maximum(w+.5,0),np.maximum(-w-2.5,0)
    q=b.ask('noise',RATE,(d,d),th,p,[1],0,5e-4,997,0,0,19,19,1)            # silence can fall into a quiet pattern, a tone tells
    if q[1]>0: return (4e3,)
    m=reach(b,th,p,d,max(.05,want-.2)); m=1 if m>.7071 else m          # the running code holds its input there
    j=3*np.mean(up**2)+up.max()+.25*np.mean(down**2)+2*max(0,r[0]-silence+1)+2*max(0,q[0]-tone+1)+(300*(want-m)+20 if m<want else 0)
    return j,p,e,r[0],q[0],m
if __name__=='__main__':
    name,d,want,sec,src,dst=sys.argv[1],float(sys.argv[2]),float(sys.argv[3]),float(sys.argv[4]),sys.argv[5],sys.argv[6]
    b=Bench(); x=pack([complex(*p) for p in json.load(open(src))['poles']]); t0=time.time(); best=[1e9,x]; n=0
    def J(x):
        global n; n+=1
        if time.time()-t0>sec: return 1e9
        j=score(b,name,poles(x),d,want)[0]
        if j<best[0]: best[:]=[j,x.copy()]
        return j
    rng=np.random.default_rng(1); k=0
    while time.time()-t0<sec:                                          # each run starts at the best point, with a new simplex around it
        s=np.vstack([best[1]]+[best[1]+np.eye(len(x))[i]*rng.choice([-1,1])*(.15 if k==0 else .06) for i in range(len(x))])
        minimize(J,best[1],method='Nelder-Mead',options=dict(maxiter=300,xatol=1e-3,fatol=1e-2,adaptive=True,initial_simplex=s)); k+=1
    of,th,(silence,tone),_=TARGET[name]; j,p,e,a,t,m=score(b,name,poles(best[1]),d,want)
    json.dump(dict(name=name,dither=[d,d if name.startswith('five') else .015],reach=want,th=th,poles=[[float(v.real),float(v.imag)] for v in p]),open(dst,'w'))
    print(f'{name} dither {d}: score {j:.2f} after {n} trials; silence {a:.1f} ({of} {silence}), -60 dBFS {t:.1f} ({tone}), reach {m:.3f}\n  against the curve',np.round(e,1),'\n  poles',np.round(p[p.imag>=0],4))
