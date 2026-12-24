# SPDX-License-Identifier: MIT
"""The 89 amplitudes of EARLY_FALL in src/cosines.rs: the flattest pass band a kernel of 52 source samples can have when it is
13 dB down at the source's Nyquist frequency and its slope and images stay inside a mask drawn along a printed curve.
Run: OPENBLAS_NUM_THREADS=1 python3 early_fall.py > early_fall.out
"""
import warnings
import numpy as np
from scipy.optimize import linprog, OptimizeWarning

# SOURCE: own | docs/dsp/short-notes.md "The two ringing designs", finite Fourier series and its exact continuous transform.
def solve(span, corner):
    last = round(1.7*span)
    j = np.arange(last+1)

    def basis(f):
        x = span*np.array(f).reshape(-1, 1)
        a = np.sinc(x-j)+np.sinc(x+j)
        a[:, 0] /= 2
        return a

    # SOURCE: public | Sautium, HQPlayer atlas v1, 2026, https://sautium.net/hqplayer/atlas/
    # SOURCE: own | docs/dsp/short-notes.md "The two ringing designs", amplitude masks, 32 intervals per Fourier bin.
    f = np.arange(span*2*32)/(span*32)
    A = basis(f)
    pb = f <= .454
    envelope = np.interp(f, [
        0, .24, .41, .454, .462, .482, .49, .5, .51, .546, .584,
        .77, .95, 1., 1.1, 1.43, 1.49, 1.58, 1.64
    ], [
        .00011, .00011, .0014, .008, .02, .3, .4, .25, .12, .0042, .001,
        .00011, 1.5e-5, 5e-7, 1e-5, 8e-6, 2e-6, 1e-7, 2e-9
    ])
    low = np.where(pb, 1-envelope, 0)
    high = np.where(pb, 1+envelope, np.where(f>=.5, envelope, 1.01))
    low[f>.5] = envelope[f>.5]*.15
    low[f>.77] = envelope[f>.77]*.12
    low[f>last/span-.09] = -1e-10
    low[(f>.5) & (f<.546)] = .00060
    low[f==.5] = .19
    high[f==.5] = .224

    # SOURCE: common | weighted Chebyshev approximation by linear programming.
    weight = np.tile(envelope*pb, 2)
    inequalities = np.column_stack([np.vstack([A, -A]), -weight])
    rhs = np.r_[high, -low]-weight
    # SOURCE: own | docs/dsp/short-notes.md "The two ringing designs", DC, -3 dB and endpoint derivative constraints.
    E = np.vstack([basis(0), basis(corner), (-1.)**j*np.where(j==0,1,2),
                   (-1.)**j*(j/last)**2, (-1.)**j*(j/last)**4])
    with warnings.catch_warnings():
        warnings.filterwarnings('ignore', 'Unrecognized options.*threads', OptimizeWarning)
        # SOURCE: own | docs/dsp/short-notes.md "The two ringing designs", solve to within the reserved lift and limit threads.
        res = linprog(np.r_[np.zeros(last+1), 1], inequalities, rhs,
                      A_eq=np.column_stack([E, np.zeros(len(E))]),
                      b_eq=[1, 10**(-3/20), 0, 0, 0], bounds=(None, None),
                      options={'threads': 1, 'primal_feasibility_tolerance': 1e-10,
                               'dual_feasibility_tolerance': 1e-10})
    if not res.success:
        raise RuntimeError(res.message)
    coefs = res.x[:-1]
    # SOURCE: own | docs/dsp/short-notes.md "The two ringing designs", oversampled screening beyond the design grid.
    lo = min((basis(np.arange(i, i+2048)/(span*512))@coefs).min()
             for i in range(0, 8*span*512, 2048))
    print(f'{span:3d} {corner:.5f} {res.fun:.6f} {lo:+.6e} {coefs[span]:.6e}')
    return coefs

if __name__ == '__main__':
    print('length  -3 dB at  weighted error  smallest H up to 8x')
    for length, edge in [(48, .480), (50, .480), (50, .4805), (52, .4805), (52, .4813)]:
        c = solve(length, edge)
    print('\nThe last one, as amplitudes of cos(2 pi k t / 52)')
    for v in np.where(np.arange(len(c)) == 0, c, 2 * c) / 52: print(f'    {float(v)!r},')
