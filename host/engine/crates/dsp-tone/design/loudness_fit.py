#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Default loudness shelves from ISO 226:2003. Argument: the file iso226.m of the IoSR Matlab Toolbox (MIT, Univ. of Surrey,
https://github.com/IoSR-Surrey/MatlabToolbox), which has the tables.
Need(f, drop) = what must be added when music mastered at REF phon is played `drop` dB lower."""
import re, sys, numpy as np, math
from scipy.optimize import least_squares
from matched_proto import proto, ha
t=open(sys.argv[1],encoding='latin1').read()
def tab(name):
    s=re.search(r'params\.'+name+r'\s*=\s*\[(.*?)\]',t,re.S).group(1); return np.array([float(x) for x in s.replace('...',' ').split()])
F,AF,LU,TF=tab('f'),tab('alpha_f'),tab('L_U'),tab('T_f')
def spl(p): A=.00447*(10**(.025*p)-1.15)+(.4*10**((TF+LU)/10-9))**AF; return 10/AF*np.log10(A)-LU+94
def need(ref,drop): return (spl(ref-drop)-(ref-drop))-(spl(ref)-ref)
db=lambda n,d,f:20*np.log10(abs(ha(n,d,f)))
REF=80
for drop in (10,20,30,40): print('need at',drop,'dB down:',dict(zip(F[[0,2,5,8,11,14,17,20,23,26,28]].tolist(),np.round(need(REF,drop),1)[[0,2,5,8,11,14,17,20,23,26,28]].tolist())))
def model(p,f,k=1.):
    lo=proto('lshelf',p[0],p[1],p[2]); hi=proto('hshelf',p[3],p[4],p[5])
    def part(c,g):
        H=ha(*c,f); m=(10**(k*g/20)-1)/(10**(g/20)-1); return 1+m*(H-1)      # fixed filter, mixed in
    return 20*np.log10(abs(part(lo,p[2])*part(hi,p[5])))
full=40; sel=F<=10000
r=least_squares(lambda p:(model(p,F[sel])-need(REF,full)[sel]),[80,.5,20,8000,.7,4],bounds=([30,.2,1,3000,.3,.1],[300,1,40,12000,1,15]))
p=r.x; print('\nfit at 40 dB down: low f %.1f Q %.3f g %.2f   high f %.0f Q %.3f g %.2f'%tuple(p),'  rms %.2f max %.2f dB (20 Hz-10 kHz)'%(np.sqrt(np.mean(r.fun**2)),max(abs(r.fun))))
R=[60,.5,18,8000,.7,5]
for q,name in ((p,'fitted'),):
    print(name,'law check, level proportional to dB of volume below the upper bound:')
    for drop in (10,20,30,40):
        e=model(q,F,drop/full)-need(REF,drop); print('  %2d dB down: rms %.2f  max %.2f dB, 20 Hz-10 kHz'%(drop,np.sqrt(np.mean(e[sel]**2)),max(abs(e[sel]))))
rr=np.round([p[0],p[1]*100,p[2]*2,p[3]/100,p[4]*100,p[5]*2]); q=[rr[0],rr[1]/100,rr[2]/2,rr[3]*100,rr[4]/100,rr[5]/2]
print('rounded',q,'max err %.2f'%max(abs((model(q,F)-need(REF,full))[sel])))
print('\nhalf-level shape: mixing a fixed 12 dB shelf down to 6 dB, against a cookbook 6 dB shelf (max difference, dB)')
f=np.geomspace(5,20000,2000)
for Q in (.5,.7071,1):
    H=ha(*proto('lshelf',100,Q,12),f); m=(10**.3-1)/(10**.6-1); a=20*np.log10(abs(1+m*(H-1)))
    best=min((max(abs(a-db(*proto('lshelf',100*s,Q,6),f))),s) for s in np.linspace(.6,1.2,121)); print('  Q %.3f: same f %.2f dB; f x %.2f: %.2f dB'%(Q,max(abs(a-db(*proto('lshelf',100,Q,6),f))),best[1],best[0]))

print('\n--- cookbook shelves whose LEVEL alone is scaled with the volume (f and Q fixed), one fit over 10, 20, 30 and 40 dB down')
def model2(p,f,k): return db(*proto('lshelf',p[0],p[1],p[2]*k),f)+db(*proto('hshelf',p[3],p[4],p[5]*k),f)
def joint(p,s): return np.concatenate([model2(p,F[s],d/40)-need(REF,d)[s] for d in (10,20,30,40)])
sel=F<=12500
r=least_squares(lambda p:joint(p,sel),[80,.5,20,10000,.7,6],bounds=([30,.2,1,8000,.5,.1],[300,1,40,12000,.8,15])); p=r.x
print('fit: low f %.1f Q %.3f g %.2f   high f %.0f Q %.3f g %.2f'%tuple(p),' rms %.2f max %.2f dB'%(np.sqrt(np.mean(r.fun**2)),max(abs(r.fun))))
for q in ([p[0],p[1],p[2],p[3],p[4],0],[100,.4,22,10000,.7,6],[100,.4,22,10000,.7,8],[110,.4,22,10000,.7,6],[110,.4,22,10000,.7,8]):
    print('candidate',np.round(q,3))
    for d in (10,20,30,40):
        e=model2(q,F,d/40)-need(REF,d); print('  %2d dB down: rms %.2f max %.2f dB at %g Hz'%(d,np.sqrt(np.mean(e**2)),max(abs(e)),F[np.argmax(abs(e))]))
print('\nreference level: need at 63 Hz and 12.5 kHz, 40 dB down, for REF = 70, 80, 90 phon:',[(ref,np.round(need(ref,40)[[5,28]],1).tolist()) for ref in (70,80,90)])
