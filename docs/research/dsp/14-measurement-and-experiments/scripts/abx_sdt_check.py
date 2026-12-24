# SPDX-License-Identifier: MIT
"""Boley and Lester 2009 (AES 127) recomputed: their Table 2, worked example and variance formula; then what response bias does to a binomial test."""
import numpy as np
from scipy.stats import norm,binom
from scipy.optimize import brentq
P=norm.cdf; z=norm.ppf; f=norm.pdf
print("1. their Table 2: chance of 'at least' and of 'at most' under guessing, and the smallest score with p<=0.05 one-sided")
hi=[8,8,9,9,10,11,11,12,12,13,14,14,15,15,16,17]; lo=[1,2,2,3,3,3,4,4,5,5,5,6,6,7,7,7]
for n,a,b in zip(range(10,26),hi,lo):
    s=next(k for k in range(n+1) if binom.sf(k-1,n,.5)<=.05); print("   n %2d: >=%2d %.4f | <=%d %.4f | both %.4f | correct >=%d%s"%(n,a,binom.sf(a-1,n,.5),b,binom.cdf(b,n,.5),binom.sf(a-1,n,.5)+binom.cdf(b,n,.5),s,'' if s==a else '   <-- differs'))
print("   60 of 100: %.4f"%binom.sf(59,100,.5))
pabx=lambda d:P(d/2**.5)*P(d/6**.5)+P(-d/2**.5)*P(-d/6**.5)          # topic 05's first ABX closed form
H,F=.6,.2; D=z(H)-z(F); inv=lambda D:brentq(lambda d:pabx(d)-P(D/2),0,9); d=inv(D)
print("2. worked example: z(H)-z(F) %.4f, unbiased Pc %.4f, d' from topic 05's formula %.4f (paper 1.765), c %.4f (paper 0.2941)"%(D,P(D/2),d,-(z(H)+z(F))/2))
n=50; vz=H*(1-H)/(n*z(H)**2)+F*(1-F)/(n*z(F)**2); vf=H*(1-H)/(n*f(z(H))**2)+F*(1-F)/(n*f(z(F))**2); sl=(inv(D+1e-4)-inv(D-1e-4))/2e-4
print("   variance with z^2 as printed %.4f (paper 0.0793); with the normal density squared %.4f, which is that of z(H)-z(F); slope d'(ABX) per unit of it %.3f"%(vz,vf,sl))
se=sl*vf**.5; print("   standard error of the ABX d': %.3f, 95%% interval %.2f to %.2f; endpoint method %.2f to %.2f (paper 1.1021 to 2.3169; its own subtraction gives %.4f)"%(se,d-1.96*se,d+1.96*se,inv(D-1.96*vf**.5),inv(D+1.96*vf**.5),1.765-.5519))
print("   as printed, the variance at F=0.5 is infinite and at H=0.99 (n 50) it is %.5f; correct: %.3f"%(.0099/(50*z(.99)**2),.0099/(50*f(z(.99))**2)))
print("3. a guesser who says 'A' on 90 % of trials, 20 trials, 14 right needed: chance of passing, 400000 runs")
r=np.random.default_rng(4); R=400000; ans=r.random((R,20))<.9; coin=r.random((R,20))<.5; print("   X by a fair coin each trial: %.4f (binomial %.4f)"%(((ans==coin).sum(1)>=14).mean(),binom.sf(13,20,.5)))
fix=np.zeros(20,bool); fix[:14]=1; print("   X = A on 14 of the 20 trials, known only afterwards: %.4f"%((ans==fix).sum(1)>=14).mean())
print("4. two intervals, d'=1: share right and trials for 80 % power when the listener leans to one interval by c")
for c in (0,.25,.5,1): p=(P(1/2**.5-c)+P(1/2**.5+c))/2; print("   c %.2f: %.3f, n %d"%(c,p,next(n for n in range(5,900) if binom.sf(int(binom.ppf(.95,n,.5)),n,p)>=.8)))
