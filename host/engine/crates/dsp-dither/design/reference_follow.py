# SPDX-License-Identifier: MIT
"""Independent 50-digit check. python3 reference_follow.py > ../tests/follow.txt
Needs mpmath, numpy and scipy. Uses matrix solves, Newton, a scalar DFT and a single time-varying polynomial.
"""
import mpmath as mp
import numpy as np
from scipy.linalg import solve_toeplitz
from reference import checksum, dither, times
import generator

mp.mp.dps = 50
M = mp.mpf
PI = mp.pi

# SOURCE: public | same observations as choices.py, from the project's hearing survey
HZ = [20, 50, 100, 200, 500, 1000, 2000, 3000, 4000, 6000, 8000, 10000, 12500, 14000, 16000, 18000, 20000]
SPL = [78.5, 44., 26.5, 14.4, 4.4, 2.4, -1.3, -5.8, -5.4, 4.3, 12.6, 13.9, 12.3, 18.4, 40.2, 73.2, 90]


def db(p):
    return 10*np.log10(np.maximum(p, 1.e-100))


def ath(f):
    return 10**(np.interp(f, HZ, SPL)/10)


def erb(f):
    return 24.7*(1+.00437*f)


def quiet_weight(f, rate):
    # Guard against giving away bass or the top octave. Spare bandwidth lets
    # us protect unweighted in-band error too at the higher rates.
    floor = np.interp(f,[1200,3200,5000,8000,11000,14000,15500,17000,18000,20000],
                      [.62,.02,.02,.08,.06,.024,.017,.00205,.0001,0])
    floor += .12 * np.clip((rate-48000)/96000, 0, 1)
    return (erb(f)/400/ath(f) + floor) * (f <= 20000)


def lpc(r):
    return np.r_[1., solve_toeplitz(r[:-1], -r[1:])]


def basis(rate, n, order):
    f = (np.arange(n)+.5)*rate/(2*n)
    return f, np.cos((2*np.pi/rate)*np.outer(np.arange(order+1),f))/n


def quiet(rate, cap=None, order=32):
    if cap is None:
        cap = 12 if rate <= 48000 else 11
    f, b = basis(rate,2048,order)
    r = b @ quiet_weight(f,rate)
    a, z = 0, 1
    for _ in range(60):
        price = (a+z)/2
        h = lpc(r+np.r_[price,np.zeros(order)])
        if db(h@h) > cap or sum(abs(h)) > 12:
            a = price
        else:
            z = price
    return lpc(r+np.r_[z,np.zeros(order)]), z


def interp(f, x, y):
    if f <= x[0]:
        return M(str(y[0]))
    j = next(j for j in range(1,len(x)) if f <= x[j])
    t = (f-x[j-1])/(x[j]-x[j-1])
    return (1-t)*M(str(y[j-1]))+t*M(str(y[j]))


def threshold(f):
    return 10**(interp(f,HZ,SPL)/10)


def width(f):
    return M('24.7')*(1+M('.00437')*f)


def solve(r, price=0):
    a = mp.matrix([[r[abs(i-j)] for i in range(len(r)-1)] for j in range(len(r)-1)])
    a += price*mp.eye(a.rows)
    h = mp.cholesky_solve(a, -mp.matrix(r[1:]))
    return h,a


def design(rate):
    r = [0]*33
    size = 2048
    for k in range(size):
        a = (k+M('.5'))*PI/size
        f = rate*a/(2*PI)
        if f > 20000:
            break
        guard = interp(f,[1200,3200,5000,8000,11000,14000,15500,17000,18000,20000],
                       [.62,.02,.02,.08,.06,.024,.017,.00205,.0001,0])
        w = width(f)/400/threshold(f) + guard + M('.12')*min(1,max(0,M(rate-48000)/96000))
        c = 2*mp.cos(a)
        prev, now = c/2, 1
        for j in range(len(r)):
            r[j] += now*w/size
            prev,now = now,c*now-prev
    # Start at the double-precision root and refine to 40 places.
    price = M(quiet(rate)[1])
    for _ in range(6):
        h,a = solve(r,price)
        error = 1+mp.fdot(h,h)-10**M('1.2' if rate <= 48000 else '1.1')
        if abs(error) < M('1e-40'):
            assert sum(map(abs,h)) < 11
            return [1]+list(h)
        price += error/(2*mp.fdot(h,mp.cholesky_solve(a,h)))
    raise ValueError("price")


def targets(x, rate, n):
    size = int(14000*n/rate)
    roots = [mp.expjpi(M(-2*j)/n) for j in range(n)]
    w = [M('.42')-M('.5')*z.real+M('.08')*(z*z).real for z in roots]
    scale = 4/(n*mp.fdot(w,w))
    prev = [0]*size
    hop = n//2
    x = [0]*hop+x
    for start in range(0,len(x)-n+1,hop):
        block = [a*b for a,b in zip(x[start:],w)]
        p = [scale*abs(mp.fdot(block,(roots[j*k%n] for j in range(n))))**2 for k in range(size+10)]
        p[0] /= 2
        c = []
        for k in range(1,size+1):
            f = M(rate*k)/n
            d = max(1,int(width(f)*n/(2*rate)))
            v = max(0,sum(p[k-d:k+1+d])*200000/threshold(f)-M('.01'))
            c.append(M('.9')*v/(1+v)*min(1,width(f)/500)**2)
        credit = list(map(min,c,prev))
        prev = c
        r = []
        edge = M(40000)/rate
        for j in range(17):
            a = 1 if j == 0 else 0
            lower = mp.fdot(credit, (roots[k*j%n].real for k in range(1,size+1)))
            upper = a - edge*mp.sincpi(j*edge)
            r.append(a - 2*lower/n - M('.8')*upper*sum(credit)/size)
        g,_ = solve(r)
        yield [1]+list(g*M('.75')/max(M('.75'),sum(map(abs,g))))


def trial(rate, n, bits, seed):
    q = design(rate)
    hop = n//2
    # Exact dyadics. Broad input, sudden cut, then recovery.
    x = [M(((j*40503+12345)%65536)-32768)/(2**(26 if 3*hop<=j<6*hop else 17)) for j in range(8*hop)]
    state = generator.split_mix(seed)
    polynomials = [q+[0]*16]*2 + [times(q,g) for g in targets(x,rate,n)]
    errors = [M(0)]*48
    words = []
    for j,s in enumerate(x):
        i,k = divmod(j,hop)
        t = mp.sin(PI*(k+1)/n)**2
        a,b = polynomials[i:i+2]
        v = s*2**(bits-1)+(1-t)*mp.fdot(a[1:],errors)+t*mp.fdot(b[1:],errors)
        y = int(mp.nint(v+dither('triangular',state,None)))
        errors = [y-v]+errors[:-1]
        words.append(y << (32-bits))
    print(rate,bits,seed,hop,checksum(words),flush=True)


if __name__ == '__main__':
    for case in [(44100,256,16,1),(96000,512,18,23),(192000,1024,20,44)]:
        trial(*case)
