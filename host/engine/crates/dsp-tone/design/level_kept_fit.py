# SPDX-License-Identifier: MIT
"""`headphone-level-kept`: what is assumed about headphones, ears and seatings (timed/fit.rs), and how much boost pays, on 64 invented headphones with
eight measurements each: one or three of them make the correction, the other five are the ears it is judged on.
    python3 level_kept_fit.py        under a minute"""
import numpy as np
from scipy.linalg import solve
from timed_design import k_weight
f = np.geomspace(20, 20000, 241)
rms = lambda x: np.sqrt(np.mean(x**2)); shelf = lambda fc: 1/(1+(f/fc)**3)
def bell(fc, q, g): a = 10**(g/40); z = q*(f/fc-fc/f); return 10*np.log10((z*z+a*a)/(z*z+1/(a*a)))
def population(seed, count=8):
    """What the headphone has, then for each measurement another ear and another seating."""
    rng = np.random.default_rng(seed); U, N = rng.uniform, rng.normal
    base = N(0, 3)*shelf(U(60, 200))+N(0, 2.5)*(1-shelf(U(1800, 9000)))
    for _ in range(9): fc = 2**U(5.2, 13.6); base = base+bell(fc, U(.55, 3.8), N(0, 2.8))
    dip, strength = U(7400, 10400), U(4, 15)
    for _ in range(count):
        y = base-N(0, 1.8)*shelf(U(60, 155)); y = y+bell(U(500, 3500), U(.5, 1.8), N(0, 1)); y = y+bell(U(3500, 6000), U(1.4, 4.6), N(0, 2.25))
        y = y+bell(dip*2**N(0, .19), U(3, 11), -strength*U(.4, 1.4)); y = y+bell(U(6600, 15500), U(3, 9), U(2, 8)); yield y+N(0, 2)*(1-shelf(6500))
def estimate(y, m, narrow=True):
    """The correction asked for, from the mean of m measurements. narrow=False: above 7 kHz only broad parts are taken for the headphone's."""
    d = np.subtract.outer(np.log2(f), np.log2(f)); k = lambda a, s: np.outer(a, a)*np.exp(-.5*(d/s)**2)
    def fade(lo, hi): t = np.clip(np.log(f/lo)/np.log(hi/lo), 0, 1); return t*t*(3-2*t)
    fine, ear, seal, one = 1-fade(4000, 7000), fade(2300, 8500), shelf(105), np.ones(len(f))
    common = k(2.5*one, .87)+k((1 if narrow else 0)+fine, .30)+k(.85*fine, .103)
    varies = 3*np.outer(seal, seal)+k(.48+1.3*ear, .48)+k(.12+3*ear, .132)
    c, b = solve(common+varies/m+.22**2*np.eye(len(f)), np.array([y, one]).T, assume_a="pos").T; return -common@(c-b*c.sum()/b.sum())
def level_kept(y, cap):
    """Cut off at `cap` and -10 dB, moved so that pink noise stays as loud."""
    lo, hi, k = -1000., 1000., k_weight(f)
    for _ in range(40):
        m = (lo+hi)/2
        if np.sum(k*(10**(np.clip(y-m, -10, cap)/10)-1)) > 0: lo = m
        else: hi = m
    return np.clip(y-m, -10, cap)
if __name__ == "__main__":
    all_ = [np.array(list(population(s))) for s in range(64)]; use = (f >= 100) & (f <= 10000); mid = (f >= 100) & (f <= 5000)
    off = lambda x: rms((x-x[:, mid].mean(1)[:, None])[:, use])
    print(f"no correction: {np.sqrt(np.mean([off(t[3:])**2 for t in all_])):.3f} dB rms off at other ears, 100 Hz to 10 kHz")
    for narrow, caps in ((True, (3, 4, 5, 6)), (False, (4,))):
        for m in (1, 3):
            for cap in caps:
                h = [level_kept(estimate(t[:m].mean(0), m, narrow), cap) for t in all_]
                print(f"{'as used' if narrow else 'only broad parts above 7 kHz'}, {m} measurements, {cap} dB at most: {np.sqrt(np.mean([off(t[3:]+c)**2 for t, c in zip(all_, h)])):.3f} dB off, highest boost {np.mean([c.max() for c in h]):.2f}")
