# SPDX-License-Identifier: MIT
"""Design of the least-ringing filter: the 29 numbers in src/cosines.rs.

The kernel h(t), t in source samples, is zero for |t| > W and inside it a sum of cosines
    h(t) = sum_k a_k cos(pi k t / W),  k = 0..K
so its response H(f), f in units of the source rate, is linear in a. "Least ringing" is taken as the least RMS
duration: minimise the integral of t^2 h(t)^2 subject to limits on the response. That is a convex problem with one answer.
SOURCE: common | RMS duration as the spread of a signal (Gabor 1946); cosine-sum kernel = frequency sampling with free samples
        (Rabiner, Gold and McGonegal 1970)
Run: python3 least_ringing.py > least_ringing.out
"""
import numpy as np
from scipy.optimize import linprog
from scipy.special import i0
from qp import solve_qp
from printed import figures, PRINTED

W, K = 22, 28
# Limits. The printed figures they have to beat are in printed.py (least-ringing-44).
FLAT = [(0, 1e-4), (0.25, 1e-4), (20 / 48, 1.8e-3), (20 / 44.1, 5e-3)]           # largest |H - 1| at f
IMAGES = [(24.1 / 44.1, 60), (28 / 48, 72), (68.2 / 88.2, 95), (0.95, 110), (8, 110)]   # least attenuation in dB at f
EDGE = (0.4638, 0.0995)                                                          # not more than 0.1 dB down until here

def spectrum(f, W, K):
    """Rows H(f) for each cosine: the transform of cos(pi k t / W) on [-W, W]."""
    k = np.arange(K + 1); a = 2 * W * np.atleast_1d(f)[:, None]
    return W * (np.sinc(a - k) + np.sinc(a + k))

def spread(W, K, power, n=4000):
    """The matrix of the integral of t^power h(t)^2 (midpoint rule, exact enough for these smooth products)."""
    t = (np.arange(n) + 0.5) / n * W; c = np.cos(np.pi * np.outer(t, np.arange(K + 1)) / W)
    return 2 * W / n * (c.T * t ** power) @ c

def limits(W, K, flat, images, edge):
    """Rows A, b with A a <= b, each scaled by its own limit, and which rows a common factor may relax."""
    fp = np.linspace(0, flat[-1][0], 60 + 12 * W)
    fs = np.concatenate([np.linspace(images[0][0], 1.6, 40 * W), np.linspace(1.6, 8, 60 * W)])
    dp = np.exp(np.interp(fp, *zip(*[(f, np.log(d)) for f, d in flat])))
    ds = 10 ** (-np.interp(fs, *zip(*images)) / 20)
    P, S, E = spectrum(fp, W, K) / dp[:, None], spectrum(fs, W, K) / ds[:, None], spectrum(np.linspace(flat[-1][0], edge[0], 12), W, K)
    A = np.vstack([P, -P, S, -S, -E])
    b = np.concatenate([1 / dp, -1 / dp, 0 * ds, 0 * ds, np.full(len(E), -10 ** (-edge[1] / 20))])
    soft = np.concatenate([np.ones(2 * len(dp) + 2 * len(ds)), np.zeros(len(E))])
    # the kernel and its second derivative end at zero, so the far images fall fast
    k = np.arange(K + 1); ends = np.array([(-1.0) ** k, (-1.0) ** k * k ** 2 / K ** 2])
    return A, b, soft, ends

def reachable(W, K, flat=FLAT, images=IMAGES, edge=EDGE):
    """Smallest common factor on all limits (1 or less: they can be met with this length)."""
    A, b, soft, ends = limits(W, K, flat, images, edge)
    r = linprog(np.eye(K + 2)[-1], A_ub=np.hstack([A, -soft[:, None]]), b_ub=b, A_eq=np.hstack([ends, np.zeros((2, 1))]),
                b_eq=[0, 0], bounds=[(None, None)] * (K + 1) + [(0, None)], method='highs')
    return r.x[-1] if r.x is not None else np.inf

def design(W, K, flat=FLAT, images=IMAGES, edge=EDGE, power=2):
    A, b, soft, ends = limits(W, K, flat, images, edge)
    N = np.linalg.svd(ends)[2][2:].T                       # every a that satisfies the end conditions is N y
    P = N.T @ spread(W, K, power) @ N
    y, violation, _ = solve_qp(P / np.trace(P), np.zeros(N.shape[1]), A @ N, b + soft)
    return N @ y, violation

def taps(a, W, up):
    n = np.arange(-W * up + 1, W * up)
    h = np.cos(np.pi * np.outer(n, np.arange(len(a))) / (W * up)) @ a
    return h * up / h.sum()

def rms_ms(h, up, source_hz=44100):
    n = np.arange(len(h)); c = (n * h * h).sum() / (h * h).sum()
    return 1000 * np.sqrt((((n - c) ** 2) * h * h).sum() / (h * h).sum()) / (up * source_hz)

def line(name, h):
    r = figures(h, 16, 44100, len(h) // 2)
    print(f"{name:34s} {r['f01']/1e3:7.3f} {r['f3']/1e3:7.3f} {r['nyq']:5.1f} {r['image']:6.1f} {r['ripple']:7.4f} "
          f"{r['pre60']:5.2f} {r['pre100']:5.2f} {r['length']:6.1f} {rms_ms(h, 16):8.4f}")

if __name__ == '__main__':
    np.set_printoptions(linewidth=120)
    print('1. Shortest length that can meet the limits: common factor needed on all limits (<= 1 is enough)')
    for w in range(18, 26):
        print(f'   half-width {w:2d}: ' + '  '.join(f'K = W+{d}: {reachable(w, w + d):6.3f}' for d in (4, 6, 8)))
    print('   the same with 13 dB at the source Nyquist, the printed figure, asked for as well (images only 50 dB)')
    soft_images = [(f, d - 10) for f, d in IMAGES]
    def with_nyquist(w, d):
        A, b, soft, ends = limits(w, w + d, FLAT, soft_images, EDGE)
        A = np.vstack([A, spectrum(0.5, w, w + d)]); b = np.append(b, 10 ** (-13 / 20)); soft = np.append(soft, 0)
        r = linprog(np.eye(w + d + 2)[-1], A_ub=np.hstack([A, -soft[:, None]]), b_ub=b, A_eq=np.hstack([ends, np.zeros((2, 1))]),
                    b_eq=[0, 0], bounds=[(None, None)] * (w + d + 1) + [(0, None)], method='highs')
        return r.x[-1] if r.x is not None else np.inf
    for w in (22, 24, 26, 28):
        print(f'   half-width {w:2d}: K = W+6: {with_nyquist(w, 6):6.3f}')

    print('\n2. The design, and others beside it (44.1k to 705.6k; frequencies in kHz, times in ms, length in source samples)')
    print(f"{'':34s} {'-0.1 dB':>7s} {'-3 dB':>7s} {'Nyq':>5s} {'images':>6s} {'ripple':>7s} {'>-60':>5s} {'>-100':>5s} {'length':>6s} {'RMS ms':>8s}")
    p = PRINTED['least-ringing-44'][44100]
    print(f"{'printed for its public counterpart':34s} {p[0]:7.3f} {p[1]:7.3f} {p[4]:5.1f} {p[5]:6.1f} {p[6]:7.4f} {p[8]:5.1f} {p[9]:5.1f} {'>='+str(p[11]):>6s}")
    a, violation = design(W, K); line('least ringing, W = 22 (chosen)', taps(a, W, 16))
    b4, _ = design(W, K, power=4); line('  weight t^4 instead of t^2', taps(b4, W, 16))
    for w, drop in ((21, 4), (20, 10), (24, 0)):
        im = [(f, d - drop) for f, d in IMAGES]
        if reachable(w, w + 6, images=im) <= 1:
            line(f'  W = {w}, images {60 - drop} dB', taps(design(w, w + 6, images=im)[0], w, 16))
    n = np.arange(-W * 16 + 1, W * 16) / 16
    for beta, cut in ((4.8, 1.012), (5.6, 1.012), (6.4, 1.012)):
        h = np.sinc(n * cut) * i0(beta * np.sqrt(1 - (n / W) ** 2)); line(f'  Kaiser sinc, beta {beta}, cut {cut/2:.3f}', h * 16 / h.sum())

    print(f'\n3. Check on a grid 10 times finer: largest use of each limit (1 = at the limit); solver violation {violation:.1e}')
    f = np.linspace(0, FLAT[-1][0], 20001); d = np.exp(np.interp(f, *zip(*[(u, np.log(v)) for u, v in FLAT])))
    print('   flat part  ', (abs(spectrum(f, W, K) @ a - 1) / d).max())
    f = np.linspace(IMAGES[0][0], 64, 200001); d = 10 ** (-np.interp(f, *zip(*IMAGES)) / 20)
    print('   images     ', (abs(spectrum(f, W, K) @ a) / d).max())
    k = np.arange(K + 1); print('   ends       ', (-1.0) ** k @ a, ((-1.0) ** k * k ** 2) @ a)
    print('\n4. The numbers for src/cosines.rs')
    for v in a: print(f'    {v!r},'.replace('np.float64(', '').replace(')', ''))
