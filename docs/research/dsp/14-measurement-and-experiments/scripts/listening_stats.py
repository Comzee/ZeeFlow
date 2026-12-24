# SPDX-License-Identifier: MIT
"""Trials needed: ABX and 2AFC, fixed length and sequential (Wald), and what a null result rules out."""
import numpy as np
from scipy.stats import norm,binom,beta
from scipy.integrate import quad
def pc2(d): return norm.cdf(d/np.sqrt(2))
def pabx(d): # differencing-free (independent observation) unbiased ABX observer
    return norm.cdf(d/np.sqrt(2))*norm.cdf(d/2)+norm.cdf(-d/np.sqrt(2))*norm.cdf(-d/2)
def ntrials(p,a=.05,pw=.8):
    for n in range(5,20000):
        c=int(binom.ppf(1-a,n,.5))+1
        if binom.sf(c-1,n,p)>=pw: return n,c
print("1. trials for alpha 0.05 (one-sided), power 0.8")
for d in (0.5,1,1.5,2,3): print("   d'=%.1f  2AFC p=%.3f n=%s   ABX p=%.3f n=%s"%(d,pc2(d),ntrials(pc2(d)),pabx(d),ntrials(pabx(d))))
print("2. Wald sequential test, H0 p=0.5, alpha=.05 beta=.2, simulated (20000 runs), stop at 200")
rng=np.random.default_rng(2)
def sprt(p1,p,cap=200,runs=20000):
    A=np.log((1-.2)/.05);B=np.log(.2/.95); up=np.log(p1/.5);dn=np.log((1-p1)/.5)
    x=np.where(rng.random((runs,cap))<p,up,dn).cumsum(1); hu=x>=A;hd=x<=B
    iu=np.where(hu.any(1),hu.argmax(1),cap);idn=np.where(hd.any(1),hd.argmax(1),cap)
    return (np.minimum(np.minimum(iu,idn)+1,cap)).mean(),(iu<idn).mean()
for p1 in (0.7,0.75,0.8):
    n,_=ntrials(p1); a=sprt(p1,.5); b=sprt(p1,p1)
    print("   p1=%.2f fixed n=%d | nothing audible: mean %.1f trials, false alarm %.3f | true p1: mean %.1f trials, power %.3f"%(p1,n,a[0],a[1],b[0],b[1]))
print("3. what a null rules out: upper 95 % limit on proportion correct (Clopper-Pearson)")
for n,k in ((16,8),(40,20),(100,50),(100,55),(400,200)):
    u=beta.ppf(.95,k+1,n-k); print("   %d/%d: p <= %.3f, i.e. heard on at most %.0f %% of trials (2p-1), d' (2AFC) <= %.2f"%(k,n,u,200*(u-.5),np.sqrt(2)*norm.ppf(u)))
print("4. peeking at an ABX every trial and stopping at p<0.05, true guessing, cap 100")
x=rng.random((20000,100))<.5; c=x.cumsum(1); n=np.arange(1,101); pv=binom.sf(c-1,n,.5); print("   false alarm %.2f instead of 0.05"%((pv[:,4:]<.05).any(1).mean()))
