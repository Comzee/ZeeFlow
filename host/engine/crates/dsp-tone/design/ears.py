# SPDX-License-Identifier: MIT
"""An invented population of headphones, ears and seatings, to judge corrections on people they were not made for.
Sizes follow docs/research/dsp/11-.../headphone-correction.md section 3 (Moller 1995: alike to some kHz, 3 to 5 dB between people at high
frequencies, up to 20 dB at single ones, a dip that wanders between 7.5 and 10 kHz; bass 2 dB for a tight model, 7 dB and more with leaks).
It is made of resonances, dips and leaks, not of the smooth random curves that the estimator in headphone_fit.py assumes."""
import numpy as np
F = 20*2**(np.arange(int(np.log2(1000)*24)+1)/24.)                       # 1/24 octave
def bell(f0, g, w): return g*np.exp(-.5*(np.log2(F/f0)/w)**2)            # width in octaves
def shelf(f0, g, w): return g/(1+np.exp(np.clip(np.log2(F/f0)/w, -50, 50)))
def smooth(rng, sd, w): x = np.arange(-60, 61)/24.; k = np.exp(-.5*(x/w)**2); k /= np.sqrt(np.sum(k*k)); return sd*np.convolve(rng.normal(size=len(F)+120), k, "valid")
def headphone(rng, spread=1.):
    """How a model differs from the target on the average ear."""
    h = shelf(rng.uniform(60, 180), rng.normal(-2, 3.5), .5)+bell(rng.uniform(120, 350), rng.normal(1, 2), .6)
    for _ in range(rng.integers(2, 5)): h = h+bell(np.exp(rng.uniform(np.log(300), np.log(6500))), rng.normal(0, 3), rng.uniform(.12, .6))
    if rng.random() < .5: h = h+bell(rng.uniform(3500, 7000), rng.choice([-1, 1])*rng.uniform(2, 6), rng.uniform(.05, .12))        # a resonance of its own
    return spread*(h+bell(8000, rng.normal(0, 3), .7)-shelf(9000, rng.normal(0, 3), -.4))
def ear(rng, size=1.):
    """How one ear, or one measuring rig, differs from the average ear."""
    e = -bell(8600*np.exp(rng.normal(0, .12)), rng.uniform(4, 15), rng.uniform(.06, .14))-bell(13500*np.exp(rng.normal(0, .1)), rng.uniform(2, 12), rng.uniform(.05, .1))
    e = e+bell(4300*np.exp(rng.normal(0, .15)), rng.normal(0, 1.8), .3)+smooth(rng, 1., .12)*np.interp(np.log2(F), np.log2([300, 1500, 4000, 7000, 20000]), [.15, .5, 1.2, 2.2, 3.])
    return size*(e-MEAN)
MEAN = 0.
MEAN = np.mean([ear(np.random.default_rng(10_000+i)) for i in range(1500)], 0)
def seating(rng, leak=1.):
    """What putting it on again changes: a leak in the bass, small moves in the treble."""
    s = -shelf(rng.uniform(70, 220), leak*min(rng.exponential(1.6), 12), .55)
    return s+leak*1.6*shelf(130, 1, .55)+smooth(rng, 1., .1)*np.interp(np.log2(F), np.log2([500, 3000, 6000, 9000, 20000]), [.1, .3, .9, 1.8, 2.2])
