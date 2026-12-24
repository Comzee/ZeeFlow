# SPDX-License-Identifier: MIT
"""Find poles and zeros by running the code itself, dither on. Needs numpy, scipy and the bench:

cargo build --release -p dsp-dsd-follow --example fit_bench; export BENCH=<target>/release/examples/fit_bench
python3 fit.py stage NAME dither range seconds start.json out.json [advantage [loud]]
  stage 'open'  : zeros and poles          stage 'poles' : poles only, zeros kept from start.json
  stage 'loud'  : poles of the last loop of a row; start.json is the loop for full scale, out.json (if there) the point to start from.
                  Scored is the row as it runs: least audio-band error of tones at 0 dBFS and at the input limit, none overloading,
                  with the last loop put at 0.85 instead of 0.8 for a margin; range, advantage and loud have no meaning
  advantage     : dB by which audio-band noise is asked to beat the published figures (1)
  loud          : modulation of a 997 Hz tone at which the audio-band noise is compared with the published figure at -3 dBFS (0: not)
  range         : a DC and a 997 Hz ramp must reach this modulation without overload
The score is the largest excess over the published idle noise (masks.py), all three rates laid over DSD256."""
import sys,json,time
from ql import *; from masks import *
from scipy.optimize import minimize
# SOURCE: common | Nelder-Mead search (scipy)
# SOURCE: own | the score and its allowances: docs/dsp/dsd-follow-notes.md "The shapes"
FS=RATE[256]; IB=np.array([.03,.1,.2,.3,.4,.5,.6,.7,.8,.9,.98]); ADVANTAGE=float(sys.argv[8]) if len(sys.argv)>8 else 1.; LOUD=float(sys.argv[9]) if len(sys.argv)>9 else 0.
lg=lambda p:np.log(p/(1-p)); ex=lambda q:1/(1+np.exp(-np.clip(q,-30,30)))
def pack(poles):
    p=np.asarray(poles,complex); c=sorted([v for v in p if v.imag>1e-9],key=abs); r=[v.real for v in p if abs(v.imag)<=1e-9]
    while len(r)>1: a,b_=r.pop(),r.pop(); c.append(complex((a+b_)/2,3e-3))
    return np.array([w for v in c for w in (lg(abs(v)),lg(np.angle(v)/np.pi))]+[lg(r[0])])
def poles(q):
    c=[ex(q[2*i])*np.exp(1j*np.pi*ex(q[2*i+1])) for i in range(len(q)//2)]
    return np.array([ex(q[-1])]+[w for v in c for w in (v,v.conjugate())])
def layout(mask): return [f for r in mask for f in [*IB*2e4*256/r,*freqs(r)*256/r]]
def excess(d,mask):
    out={}; i=0; m=len(IB)
    for r,(ib,sh) in mask.items():
        s=d[i:i+m+5]-10*np.log10(r/256); i+=m+5
        out[r]=np.r_[10*np.log10(np.trapezoid(10**(np.r_[s[0],s[:m],s[m-1]]/10),np.r_[0,IB,1])*2e4)-ib,s[m:]-np.array(sh)]
    return out
def measure(b,th,p,d,mask,log2=20,amp=0,dc=0,seed=1):
    r=b.ask('noise',FS,d,th,[(0,p)],dc,amp,997*(amp>0),0,0,log2,19 if amp else 17,seed,*layout(mask))   # a tone needs fine bins to be taken out
    return excess(r[2:],mask) if r[1]==0 else None
def reach(b,th,p,d,start,rate=3e-7,seeds=(1,)): return min(float(b.ask('ramp',FS,d,th,[(0,p)],f,start,rate,s)[0]) for s in seeds for f in(0,997))
def allowed(r):                                                        # dB above the published curve: none in band and up to 150 kHz at DSD256
    f=freqs(r)*256/r; return np.r_[-ADVANTAGE,np.interp(f,[150e3,200e3,400e3],[0,2,3])]
def score(b,th,p,d,mask,tone,want):
    P=np.real(np.poly(p)); Z=zpoly(th)
    a=gains(P,Z)
    if abs(p).max()>=.9995 or not np.isfinite(a).any(): return 1e3
    lim=msa(a.min())
    if lim<want-.25: return 500-100*lim
    p=np.roots(normalise(P,Z)); e=measure(b,th,p,d,mask); q=measure(b,th,p,d,mask,19,amp=5e-4); t=measure(b,th,p,d,mask,19,amp=LOUD) if LOUD else e
    if e is None or q is None or t is None: return 400-100*lim
    m=reach(b,th,p,d,max(.05,min(want,.6)-.12)); m=1 if m>.7071 else m   # the running code holds its input there
    if want>.65: m=min(m,lim-.03)                                      # beyond it the linear model decides
    # silence can lock into a quiet pattern, so a -60 dBFS tone counts too, 3.5 dB allowed; then audio-band noise under a -3 dBFS tone
    e=np.concatenate([np.r_[np.maximum(e[r],q[r]-3.5)-allowed(r),(t[r][0]+mask[r][0]-tone[r]+ADVANTAGE if LOUD else [])] for r in mask])
    return e.max()+.15*np.maximum(e,-6).mean()+150*max(0,want-m)
LIMIT=.5**.5; HARD=[(0,LIMIT,997,0,0),(0,LIMIT,60,0,0),(0,LIMIT/2,18997,LIMIT/2,19997),(0,LIMIT,7001,0,0),(LIMIT,0,0,0,0),(0,.5,997,0,0),(0,.25,18997,.25,19997)]
def loud_score(b,th,full,p,d):
    p=np.roots(normalise(np.real(np.poly(p)),zpoly(th)))
    if abs(p).max()>=.9995: return 1e3
    e=[]
    for i,x in enumerate(HARD):
        r=b.ask('error',FS,d,th,[(.4,full),(.85,p)],*x,20,17,1)
        if r[1]>0 or r[0]>-60: return 500-50*i+r[0]                    # further down the list is better
        e.append(r[0])
    return float(np.mean(e))
if __name__=='__main__':
    stage,name,d,want,sec,src,dst=sys.argv[1],sys.argv[2],float(sys.argv[3]),float(sys.argv[4]),float(sys.argv[5]),sys.argv[6],sys.argv[7]
    mask=MASK[name]; b=Bench(); st=json.load(open(src)); st=st.get(name,st); nz=len(st['th'])
    x=pack([complex(*p) for p in st['poles']])
    if want>.65 and st.get('want',0)<.65: p=poles(x); x=pack(np.where(np.abs(p.imag)>0,.5*(p-1)+1,1-.5*(1-p)))
    if stage=='open': x=np.r_[np.array(st['th'])*100,x]
    if stage=='loud':
        import os; full=[complex(*p) for p in st['poles']]; x=pack([complex(*p) for p in json.load(open(dst))['poles']]) if os.path.exists(dst) else pack(np.where(np.abs(np.imag(full))>0,.5*(np.array(full)-1)+1,.5+.5*np.real(full)))
    split=lambda x:(np.abs(x[:nz])/100,poles(x[nz:])) if stage=='open' else (np.array(st['th']),poles(x))
    t0=time.time(); best=[1e9,x]; n=0
    def J(x):
        global n; n+=1
        if time.time()-t0>sec: return 1e9
        j=loud_score(b,st['th'],full,poles(x),d) if stage=='loud' else score(b,*split(x),d,mask,TONE[name],want)
        if j<best[0]: best[:]=[j,x.copy()]
        return j
    rng=np.random.default_rng(1); k=0
    while time.time()-t0<sec:                                            # every other run starts a little beside the best point
        minimize(J,best[1]*(1+(.03*rng.standard_normal(len(x)) if k%2 else 0)),method='Nelder-Mead',options=dict(maxiter=350,xatol=1e-4,fatol=5e-3,adaptive=True)); k+=1
    th,p=split(best[1]); p=np.roots(normalise(np.real(np.poly(p)),zpoly(th)))
    json.dump(dict(name=name,dither=d,want=want,th=list(map(float,th)),poles=[[float(v.real),float(v.imag)] for v in p]),open(dst,'w'))
    if stage=='loud': print(f'{name} loud: mean error {best[0]:.1f} dB after {n} trials',np.round(p,3)); sys.exit()
    print(f'{name} {stage} dither {d} range {want}: score {best[0]:.2f} after {n} trials; reach',round(reach(b,th,p,d,max(.05,want-.2),1e-7,(1,2)),3),'poles',np.round(p,3),'zeros kHz at DSD256',np.round(th*FS/2/np.pi/1e3,1))
    for tag,a in(('silence',0),('-60 dBFS',5e-4),('-3 dBFS',.354)):
        for r,e in (measure(b,th,p,d,mask,21,amp=a,seed=3) or {}).items(): print(f'    {tag:9s}',r,np.round(np.r_[e[0]+(mask[r][0]-TONE[name][r] if a>.1 else 0),e[1:]],1),flush=True)
