# SPDX-License-Identifier: MIT
"""Sequential listening tests done correctly. Exact computation by dynamic programming over (trials, correct); no simulation.
1 peeking, by the cap; 2 Wald's test with a cap: true error rates; 3 an anytime-valid test (mixture martingale, Beta(1,1) prior on p, one-sided over p>1/2) and the
upper limit it leaves; 4 what the ordinary limit does after an early stop; 5 lapses; 6 a chain of ordered pairs."""
import numpy as np
from scipy.stats import binom,beta
from scipy.special import betaln,betainc
def walk(p,cap,rule):      # rule(n,k)->'H1','H0',None ; returns dict of stop distribution
    q=np.array([1.]); hit={'H1':0.,'H0':0.,'cap':0.}; mean=0; stops=[]
    for n in range(1,cap+1):
        new=np.zeros(n+1); new[1:]+=q*p; new[:-1]+=q*(1-p); q=new
        for k in range(n+1):
            if q[k]>0:
                r=rule(n,k)
                if r is None and n==cap: r='cap'
                if r: hit[r]+=q[k]; mean+=n*q[k]; stops.append((n,k,q[k],r)); q[k]=0
    return hit,mean,stops
print("1. false alarms when stopping at the first p<0.05, looking after every trial from the 5th")
for cap in (16,25,50,100,200): print("   up to %3d trials: %.3f"%(cap,walk(.5,cap,lambda n,k:'H1' if n>=5 and binom.sf(k-1,n,.5)<.05 else None)[0]['H1']))
def wald(p1,a=.05,b=.2): A,B=np.log((1-b)/a),np.log(b/(1-a)); u,d=np.log(2*p1),np.log(2*(1-p1)); return lambda n,k:'H1' if k*u+(n-k)*d>=A else 'H0' if k*u+(n-k)*d<=B else None
print("2. Wald, H1 p1, alpha .05, beta .2, cap 60 (cap reached = not heard)")
for p1 in (.7,.75,.8):
    h0,m0,_=walk(.5,60,wald(p1)); h1,m1,_=walk(p1,60,wald(p1)); print("   p1 %.2f: false alarm %.3f, mean %.1f trials if inaudible; power %.3f, mean %.1f trials if p=p1; undecided at the cap %.3f / %.3f"%(p1,h0['H1'],m0,h1['H1'],m1,h0['cap'],h1['cap']))
def logM(n,k,p0): # mixture likelihood ratio, p uniform on (1/2,1), against p0
    tail=1-betainc(k+1,n-k+1,.5); return np.log(2*max(tail,1e-300))+betaln(k+1,n-k+1)-k*np.log(p0)-(n-k)*np.log(1-p0)
def logU(n,k,p0): return betaln(k+1,n-k+1)-k*np.log(p0)-(n-k)*np.log(1-p0)        # uniform on (0,1): two-sided, for the limits
print("3. anytime-valid: stop when the mixture ratio passes 20 (Ville: false alarm under 0.05 whatever the stopping rule)")
ev=lambda n,k:'H1' if logM(n,k,.5)>=np.log(20) else None
for cap in (40,60,100): print("   cap %3d: false alarm %.3f; power at p=.70 %.3f, .75 %.3f, .80 %.3f, .90 %.3f"%((cap,walk(.5,cap,ev)[0]['H1'])+tuple(walk(p,cap,ev)[0]['H1'] for p in (.7,.75,.8,.9))))
def upper(n,k,lim=np.log(20)): 
    g=np.linspace(max(k/n,1e-6),1-1e-9,20001); v=np.array([logU(n,k,x) for x in g]); return g[np.argmax(v>=lim)]
for n,k in ((20,10),(40,20),(60,30),(100,50),(400,200)): print("   %d/%d: anytime upper limit p<=%.3f (heard on at most %.0f %%); fixed-length limit %.3f (%.0f %%)"%(k,n,upper(n,k),200*upper(n,k)-100,beta.ppf(.95,k+1,n-k),200*beta.ppf(.95,k+1,n-k)-100))
print("4. after a Wald stop for 'not heard' (p1 .75): how often the fixed-length 95 % limit misses the true p, among those stops")
for p in (.55,.6,.65,.7,.75):
    _,_,st=walk(p,60,wald(.75)); s=[x for x in st if x[3]!='H1']; tot=sum(x[2] for x in s); cp=sum(x[2] for x in s if beta.ppf(.95,x[1]+1,x[0]-x[1])<p); av=sum(x[2] for x in s if upper(x[0],x[1])<p)
    print("   true p %.2f: stops 'not heard' %.3f of runs; limit misses in %.3f of those (%.3f of all runs); the anytime limit misses in %.3f of all runs"%(p,tot,cp/tot,cp,av))
print("5. lapses: listener who hears it on every trial but answers at random on a share g of them; power of the fixed 23-trial test (16 right needed) for true p .75")
for g in (0,.05,.1,.2): pp=.75*(1-g)+.5*g; print("   g %.2f: p %.3f, power %.3f; trials needed for 0.8: %d"%(g,pp,binom.sf(15,23,pp),next(n for n in range(10,900) if binom.sf(int(binom.ppf(.95,n,.5)),n,pp)>=.8)))
print("6. ordered chain, stop at the first pair not heard: familywise false alarm stays at 0.05; power to reach and pass pair m at 0.8 each: "+', '.join('%d: %.2f'%(m,.8**m) for m in range(1,6)))
