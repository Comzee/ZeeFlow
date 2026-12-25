# SPDX-License-Identifier: MIT
"""Generate the ladder FIRs and audit them on a separate grid. Python 3, numpy, scipy."""
import json
from pathlib import Path

import numpy as np
from scipy.linalg import toeplitz
from scipy.fft import dct

HERE = Path(__file__).resolve().parent
RATES = [base * 2**i for i in range(5) for base in (44100, 48000)]
OLD = dict(zip(RATES, ['slope-4']*4 + ['shelf-9']*2 + ['shelf-5']*2 + ['slope-15']*2))
WIDTH = .25
DRIVE = (2 + WIDTH**2)/3    # busy error variance relative to TPDF
ORDER = 48


def db(power):
    return 10 * np.log10(np.maximum(1e-35, power))


def lin(d):
    return 10.**(np.asarray(d)/10)


# SOURCE: research | docs/research/dsp/05-psychoacoustics-audibility/hearing-limits-and-ultrasound.md
# §1 ISO 389-7:2005 (as in dsp-dither/design/choices.py, own extrapolation to 20 kHz), Terhardt and §6 ERB
def threshold(f):
    hz = [20,50,100,200,500,1000,2000,3000,4000,6000,8000,10000,12500,14000,16000,18000,20000]
    spl = [78.5,44,26.5,14.4,4.4,2.4,-1.3,-5.8,-5.4,4.3,12.6,13.9,12.3,18.4,40.2,73.2,85]
    iso = np.interp(np.log(np.maximum(f,20)), np.log(hz), spl)
    k = np.clip(f,20,20000)/1000
    alt = 3.64*k**-.8 - 6.5*np.exp(-.6*(k-3.3)**2) + .001*k**4
    return iso, alt


def erb(f):
    return 24.7*(1 + .00437*f)


def reference(f, rate, mode):
    """From dsp-dither/src/design.rs, inverse Chebyshev with bisection on Nyquist gain,
    and dsp-clear/design/even.json. Both MIT in this repository."""
    z = np.exp(-2j*np.pi*f/rate)
    if mode == 'clear-24-even':
        data = json.loads((HERE / '../../dsp-clear/design/even.json').read_text())
        h = 1
        for angle,a,b in zip(data['zeros'],data['pole_a'],data['pole_b']):
            h = h * (1-2*np.cos(angle)*z+z*z) / (1+a*z+b*z*z)
        return abs(h)**2

    def shelf(order, edge, height):
        w = np.tan(np.pi * edge/rate)
        angle = np.pi * (np.arange(order)+.5)/order
        t = 1j * w * np.cos(angle)
        def warp(x):
            return (1+x)/(1-x)
        zeros = warp(t)
        lo,hi = 0,50
        for _ in range(65):
            mu = (lo+hi)/2
            poles = warp(t*np.cosh(mu)-w*np.sinh(mu)*np.sin(angle))
            if db(abs(np.prod((1+zeros)/(1+poles)))**2) < height:
                lo = mu
            else:
                hi = mu
        h = 1
        for a,b in zip(zeros,poles):
            h = h * (1-a*z)/(1-b*z)
        return abs(h)**2
    edge = min(20000,rate*20/88.2)
    if mode == 'slope-4':
        return shelf(2,edge/3,2.5)*shelf(2,edge,5.5)
    if mode == 'shelf-9':
        return shelf(9,edge,8)
    if mode == 'shelf-5':
        return shelf(5,edge,5)
    if mode == 'slope-15':
        return shelf(3,.0475*rate,9)*shelf(12,edge,.75)
    raise ValueError(mode)


# SOURCE: own | budgets in dB re triangular, minimum treble weight, size/knee/order
# of the extra penalty on ultrasound. See docs/dsp/ladder-steady.md for the trade.
COSTS = [
    (3.95, .00028, 0, 20000, 2),
    (4.15, .01, .55, 25000, 6),
    (5.50, .03, 4, 30000, 8),
    (3.15, .03, 16, 34000, 10),
    (6.65, .03, 270000, 22000, 8),
]


def weights(f, rate):
    cost, floor, strength, knee, power = COSTS[RATES.index(rate)//2]
    if rate >= 705600:
        strength *= (rate/705600)**8
    w = erb(f)/1600 * lin(-np.minimum(*threshold(f)))
    w = np.where(f < 20000, np.maximum(w, np.where(f < 14500, .035, floor)), 0)
    u = 1 + strength/(1+(f/knee)**power)
    return cost, w, u


def solve(rate, order=ORDER):
    """Positive weighted least squares for each multiplier. Bisect on the measured
    total, then verify the budget. No assumption of joint optimality for separate metrics."""
    n = 32768
    f = (np.arange(n)+.5)*rate/(2*n)
    cost, w, u = weights(f, rate)
    # SOURCE: common | linear prediction. DCT-II gives the autocorrelations.
    def mat(v):
        return toeplitz(dct(v)[:order+1]/(2*n))
    a, b = mat(w), mat(u)
    lo, hi = -18, 2
    for _ in range(54):
        mid = (lo+hi)/2
        c = a+10**mid*b
        h = np.r_[1, np.linalg.solve(c[1:,1:], -c[1:,0])]
        if db((h@h)*DRIVE) > cost:
            lo = mid
        else:
            hi = mid
    assert abs(db((h@h)*DRIVE)-cost) < .0001
    return h, 10**mid


def design(rate):
    return solve(rate)[0]


def figures(f, p, rate):
    """Predictions for busy input. 0 dBFS is a full-scale sine, 105 dB SPL."""
    iso, alt = threshold(f)
    iso[f>20000] = alt[f>20000] = 400

    def band(x,y):
        mask = (f>=x)&(f<y)
        return db(p[mask].mean()) if mask.any() else np.nan

    # Narrow-band approximation for comparison to the survey. The Rust measurements
    # separately integrate the power within each auditory filter.
    base = 105 + db(.5/32768**2/(rate/2))
    worst = [base + db(np.max(p*erb(f)*lin(-t))) for t in (iso,alt)]
    return [db(p.mean()), db(p.max()), db(p @ lin(-iso)/lin(-iso).sum()), *worst,
            band(100,10000), band(0,20000), band(20000,40000), band(40000,100000),
            db(np.mean(p/(1+(f/100000)**4))),band(20,300),
            db(np.interp(20000,f,p)), db(p[-1])]


def report():
    print('rate     mode           total  peak   ear   ISO    Ter   .1-10  0-20  20-40 40-100 LP100  <300   20k    Nyq  L1   gap')
    saved = []
    for rate in RATES:
        n = 131072
        f = np.linspace(0, rate/2, n+1)
        def row(mode, p):
            print('%6d %-14s'%(rate,mode), ' '.join('%5.1f'%x for x in figures(f,p,rate)),end='')
        for mode in [OLD[rate]] + (['clear-24-even'] if rate>=705600 else []):
            row(mode, reference(f,rate,mode))
            print()
        h, multiplier = solve(rate)
        p = abs(np.fft.rfft(h,2*n))**2
        row('ladder-steady', p*DRIVE)
        # SOURCE: research | 06-dither-noise-shaping/noise-shaping-theory-and-limits.md §5.
        # Jensen + AM/GM for the same weighted integral and drive, any order.
        _, w, u = weights(f,rate)
        weight = w+multiplier*u
        gap = db(np.mean(p*weight))-np.mean(db(weight))
        print(' %4.2f %5.3f'%(sum(abs(h)),gap))
        assert sum(abs(h)) < 6.1 and -.001 < gap < 1
        saved.append(h)
    return saved


def generate(coeffs):
    text = '// SPDX-License-Identifier: MIT\n// Generated by design/shape.py --write. Leading one omitted.\n'
    text += f'pub const ORDER: usize = {ORDER};\n'
    text += 'pub fn taps(rate: u32) -> Option<&\'static [f64; ORDER]> {\n    match rate {\n'
    for rate,h in zip(RATES,coeffs):
        text += f'        {rate} => Some(&[\n'
        for x in h[1:]:
            text += f'            {float(x)!r},\n'
        text += '        ]),\n'
    text += '        _ => None,\n    }\n}\n'
    (HERE / '../src/taps.rs').write_text(text)


if __name__ == '__main__':
    import sys
    saved = report()
    if '--write' in sys.argv:
        generate(saved)
