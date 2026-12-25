# SPDX-License-Identifier: MIT
"""The smallest set of filters that gives music what it needs, inside the peak bound.

    python3 needs.py /tmp/needs.npz && python3 fit.py /tmp/needs.npz

Structure: the plain signal plus fixed filters side by side, each with a gain h_k >= 0 that depends
on the drop alone. The absolute sum of each impulse response (L1) is known: 1 for a one-pole
low-pass, 2 for x - lowpass(x), 1 + integral |u-2| exp(-u) = 2.2707 for that done twice (S), law.sum_high for that with a part of the first (M). So the largest sample that
can come out is (g + sum h_k L1_k) times the largest that goes in, for any signal and at any moment.
`cap` is what that may be, in units of full scale at the reference volume.
Then the law: free gains turned out nearly proportional to the drop, so two slopes are fitted in their place. The low one may not raise 0 Hz over
its level at the reference; with that no tone gets louder when the volume goes down (last column).
For given corners the gains are one small smooth problem; the corners are searched on a grid, so
there is no start to be lucky with.  SOURCE: own | the parallel form with a sum bound.
"""
import itertools, sys
import numpy as np
from scipy.optimize import minimize
import hearing as h, law as chosen

np.set_printoptions(precision=2, suppress=True, linewidth=200)
L1 = {'L': 1, 'H': 2, 'S': 2 + 2 * np.exp(-2), 'M': chosen.SUM_HIGH}


def target(path):
    z = np.load(path)
    n, w, k, drops = z['need'], z['weight'], z['knots'], z['drops']
    t = []
    for d in range(len(drops)):
        ws = [np.sum(w[:, i, :, d], (0, 1, 2)) for i in range(4)]
        v = [np.sum(n[:, i, :, d] * w[:, i, :, d], (0, 1, 2)) / np.maximum(ws[i], 1e-9) for i in range(4)]
        ok = [s > .5 for s in ws] + [np.ones(len(k), bool)]
        v = np.array(v + [h.tones_need(k, 80, drops[d])])
        t.append((v * ok).sum(0) / np.sum(ok, 0))
    return k, drops, np.array(t), np.maximum(w.mean((0, 1, 2, 3, 4)), .1)


def basis(freq, kinds, corners):
    low = [1 / (1 + 1j * freq / c) for c in corners]
    b = [np.ones(len(freq), complex)]
    for k, l in zip(kinds, low):
        b.append(l if k == 'L' else 1 - l if k == 'H' else chosen.upper(l, 0 if k == 'S' else chosen.ONCE))
    return np.array(b), np.array([1] + [L1[k] for k in kinds], float)


def gains(freq, want, weight, drop, kinds, corners, cap):
    """Best gains (relative to the volume) with the 1 kHz level held; returns cost, gains."""
    b, l1 = basis(freq, kinds, corners)
    b1, _ = basis(np.array([1000.]), kinds, corners)
    w2 = weight ** 2 / np.sum(weight ** 2)
    room = cap * 10 ** (drop / 20)

    def cost(a):
        y = a @ b
        m2 = np.abs(y) ** 2 + 1e-12
        e = 10 * np.log10(m2) - want
        return w2 @ e ** 2, (2 * w2 * e * (20 / np.log(10)) / m2) @ np.real(np.conj(y) * b).T
    start = np.r_[1, np.full(len(kinds), .3 * (room - 1) / l1[1:].sum())]
    r = minimize(cost, start, jac=True, method='SLSQP', bounds=[(0, None)] * len(b), constraints=[
        {'type': 'ineq', 'fun': lambda a: room - a @ l1, 'jac': lambda a: -l1},
        {'type': 'eq', 'fun': lambda a: abs(a @ b1[:, 0]) ** 2 - 1}], options=dict(maxiter=200, ftol=1e-10))
    return r.fun, r.x


LOW, MID, TOP = (20, 25, 30, 40, 50, 65), (80, 120, 180, 260), (6000, 8000, 10000, 12000, 16000)
FAMILIES = {'LH': (LOW, TOP), 'LS': (LOW, TOP), 'LM': (LOW, TOP), 'LLH': (LOW, MID, TOP), 'LLS': (LOW, MID, TOP)}

if __name__ == '__main__':
    k, drops, t, w = target(sys.argv[1])
    use = [i for i, d in enumerate(drops) if 10 <= d <= 40]
    print('weights', w)
    for kinds, grid in FAMILIES.items():
        for cap in (1., 2.):
            found = []
            for c in itertools.product(*grid):
                each = [gains(k, t[i], w, drops[i], kinds, c, cap)[0] for i in use]
                found.append((np.sqrt(np.mean(each)), c, np.sqrt(each)))
            found.sort(key=lambda x: x[0])
            print(f'{kinds:4} cap {cap:4.0f}  rms {found[0][0]:.2f} dB at {found[0][1]}  per drop', found[0][2],
                  ' next', found[1][1], f'{found[1][0]:.2f}')

    print('one slope for each of the two ways, dB of drop times a number; rms over 5 to 40 dB down. Corners, then how much of the first high-pass is left')
    wf = np.maximum(w, .3)
    w2, use5 = wf ** 2 / np.sum(wf ** 2), [i for i, d in enumerate(drops) if d <= 40]
    law = lambda p, d: (1., min(p[0] * d, 10 ** (d / 20) - 1), p[1] * d)
    ways = lambda f, c: np.array([np.ones(len(f)), 1 / (1 + 1j * f / c[0]), chosen.upper(1 / (1 + 1j * f / c[1]), c[2])])
    fine, every = np.r_[1., np.geomspace(5, 60000, 300)], np.arange(0, 50.1, .25)
    found = []
    for c in itertools.product((25, 30, 35, 40), (5000, 6000, 7000, 8000, 9000, 10000), (0, .1, .2, .3)):
        b = ways(k, c)
        err = lambda p, i: 20 * np.log10(abs(law(p, drops[i]) @ b)) - t[i]
        r = minimize(lambda p: np.mean([w2 @ err(p, i) ** 2 for i in use5]), [.2, .08], method='Nelder-Mead', options=dict(maxiter=150))
        found.append((r.fun ** .5, c, r.x, [(w2 @ err(r.x, i) ** 2) ** .5 for i in range(len(drops))]))
    found.sort(key=lambda x: x[0])
    used = (chosen.LOW_HZ, chosen.HIGH_HZ, chosen.ONCE)
    show = found[:4] + [f for f in found if f[1] in (used, (30, 6000, 0))]
    for rms, c, p, each in show:
        l1 = np.array([1, 1, chosen.sum_high(c[2])])
        level = np.array([20 * np.log10(abs(law(p, d) @ ways(fine, c))) - d for d in every])
        total = np.array([20 * np.log10(law(p, d) @ l1) - d for d in every])
        print(f'  {c}: slopes {p[0]:.3f} {p[1]:.3f}  rms {rms:.2f}  per drop', np.array(each), 'at 2.5 and 4 kHz, 20 dB down', (20 * np.log10(abs(law(p, 20) @ ways(k, c))) - t[list(drops).index(20)])[10:12],
              f' sum of all ways at most {total.max():.1f} dB over the reference, at {every[total.argmax()]:.0f} dB down; a tone rises by at most {np.diff(level, axis=0).max():.4f} dB')
