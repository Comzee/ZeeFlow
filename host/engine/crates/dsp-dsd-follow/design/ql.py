# SPDX-License-Identifier: MIT
"""Quasi-linear model of a one-bit loop, and the pipe to examples/fit_bench.rs. Used by fit.py and row.py."""
import os,subprocess, numpy as np
from scipy.special import erfinv
G=np.r_[np.geomspace(1e-3,0.05,60),np.linspace(0.06,np.pi,440)]      # rad/sample
DG=np.gradient(G); DG=DG/DG.sum(); ZG=np.exp(1j*G); KS=np.geomspace(0.15,8,90)
def zpoly(th):
    p=np.array([1.,-1.])
    for t in th: p=np.convolve(p,[1,-2*np.cos(t),1])
    return p
# SOURCE: common | linear loop with a quantiser of gain K: NTF = Z / (Z + K (P − Z)); encirclements counted by the argument principle
def gains(P,Z):
    """Noise power gain A(K) of the loop whose quantiser has gain K; inf where that linear loop is unstable."""
    n=np.polyval(Z,ZG); q=np.polyval(P,ZG)-n; d=n+KS[:,None]*q
    turn=np.angle(d[:,1:]/d[:,:-1]).sum(1)+np.angle(d[:,0]/(Z.sum()+KS*(P.sum()-Z.sum())))
    a=(np.abs(n/d)**2@DG); a[np.abs(turn-np.pi*(len(P)-1))>1]=np.inf
    return a
# SOURCE: public | L. Risbo, "Sigma-Delta Modulators: Stability Analysis and Optimization", PhD thesis, DTU, 1994, eq. 6.15, https://orbit.dtu.dk/files/5274022/Binder1.pdf: noise gain at which a one-bit quantiser with Gaussian input runs
def a_gauss(m): return (1-m*m)/(1-m*m-2/np.pi*np.exp(-2*erfinv(m)**2))
M=np.linspace(0,.9995,4000); AM=a_gauss(M)
# SOURCE: public | Risbo 1994, as above, eq. 6.20: the largest modulation a loop holds
def msa(amin): return float(np.interp(-amin,-AM,M)) if amin<AM[0] else 0.
def normalise(P,Z):
    """The same loop with its weights scaled so that A(K) is least at K = 1 (a one-bit quantiser does not see the scale)."""
    a=gains(P,Z); i=int(np.argmin(a)); k=KS[i]
    if 0<i<len(KS)-1 and np.isfinite(a[i-1:i+2]).all(): c=np.polyfit(np.log(KS[i-1:i+2]),a[i-1:i+2],2); k=np.exp(-c[1]/2/c[0])
    return Z+k*(P-Z)
class Bench:
    def __init__(s): s.p=subprocess.Popen([os.environ['BENCH']],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
    def ask(s,cmd,fs,dither,th,poles,calm,*args):
        """dither: for quiet and for loud music; poles: complex array for quiet music; calm: the row of factors for louder music, [1] for one loop at all levels"""
        p=np.asarray(poles,complex); c=[v for v in p if v.imag>1e-12]; r=[v.real for v in p if abs(v.imag)<=1e-12]; assert len(r)==1
        w=[fs,*dither,len(th),*th,r[0]]+[x for i in range(3) for x in ((c[i].real,c[i].imag) if i<len(c) else (0,0))]+[len(calm),*calm]
        s.p.stdin.write(cmd+' '+' '.join('%.17g'%x for x in [*w,*args])+'\n'); s.p.stdin.flush()
        return np.array([float(x) for x in s.p.stdout.readline().split()])
