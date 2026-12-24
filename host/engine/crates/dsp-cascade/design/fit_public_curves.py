# SPDX-License-Identifier: MIT
"""Constants of src/recursive.rs, src/plain.rs and src/cascade.rs. What the published figures say about each filter: which textbook design reproduces them?
Published figures: Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, CC BY 4.0 (44.1 -> 705.6 kHz rows).
Run: python3 fit_public_curves.py
All designs here are one 2x stage; edges are printed in kHz for a 44.1 kHz source."""
import numpy as np, scipy.signal as ss, scipy.optimize as so
W = np.linspace(.7, 1.4, 14001)

def level_ba(zpk, w=W):
    z, p, _ = zpk; e = np.exp(1j * np.pi * np.append(1e-6, w) / 2)[:, None]
    d = 20 * (np.log10(abs(e - z)).sum(1) - np.log10(abs(e - p)).sum(1)); return d[1:] - d[0]
def level_fir(h, w=W):
    n = np.arange(len(h)) - (len(h) - 1) / 2; return 20 * np.log10(abs(np.cos(np.pi * w[:, None] / 2 * n) @ h) + 1e-300)
def edge(d, level):
    i = np.argmax(d < -level); return np.interp(-level, [d[i], d[i-1]], [W[i], W[i-1]]) * 22.05
def ring(zpk):
    y = ss.sosfilt(ss.zpk2sos(*zpk), np.r_[1, np.zeros(8000)]); p = np.argmax(abs(y)); y /= y[p]; e = p + np.argmax(y[p:] < 0)
    return [(np.nonzero(abs(y) > 10 ** (-q / 20))[0][-1] - e) / 88.2 for q in (60, 100, 140)]

# SOURCE: public | every figure called PUBLISHED below: Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, https://sautium.net/hqplayer/atlas/
print('PUBLISHED, steep: -0.1/-3/-100 dB at 20.111 20.282 21.803, stopband 120.1, ringing 4.2 / 8.4 / 12.6 ms')
# SOURCE: common | elliptic and inverse Chebyshev design, by scipy.signal.ellip and cheby2
for n, rs, rp in ((15, 120, .001), (16, 120, .001), (17, 120, .001), (18, 132, 5e-5)):
    mk = lambda w: ss.ellip(n, rp, rs, w / 2, output='zpk')
    z = mk(so.brentq(lambda w: edge(level_ba(mk(w)), 3) - 20.282, .86, .93, xtol=1e-6)); d = level_ba(z)
    print(f'  elliptic order {n}, {rp:g} dB, {rs} dB: ', *(f'{edge(d, q):.3f}' for q in (.1, 3, 100)), ' ringing', *(f'{r:.2f}' for r in ring(z)))
print('PUBLISHED, smooth: -0.1/-3/-100 dB at 20.059 20.472 21.980, stopband 119.5, ringing 2.7 / 4.9 / 7.2 ms')
for n in (28, 30, 32):
    mk = lambda w: ss.cheby2(n, 120, w / 2, output='zpk')
    ws = so.brentq(lambda w: edge(level_ba(mk(w)), 3) - 20.472, .95, 1.2, xtol=1e-6); d = level_ba(mk(ws))
    print(f'  inverse Chebyshev order {n}, 120 dB: stopband starts at {ws:.4f} x Nyquist, ', *(f'{edge(d, q):.3f}' for q in (.1, 3, 100)), ' ringing', *(f'{r:.2f}' for r in ring(mk(ws))))

# SOURCE: common | Kaiser-windowed sinc and Kaiser's beta
def kaiser(N, A, cut):
    n = np.arange(N) - (N - 1) / 2; h = np.sinc(cut / 2 * n) * np.kaiser(N, .1102 * (A - 8.7)); return h / h.sum()
for name, pub, near, As, cuts in (('plain', (20.041, 20.779, 22.673, 41.2), range(256, 277), range(150, 191, 5), np.arange(.952, .9551, .0005)),
                                  ('cascade-256', (19.726, 20.567, 22.752, 43.4), range(240, 273, 2), range(170, 231, 10), np.arange(.9435, .9476, .0005))):
    print(f'PUBLISHED, {name}: -0.1/-3/-100 dB at', *pub[:3], ' at Nyquist', -pub[3]); found = []
    w = np.array([p / 22.05 for p in pub[:3]] + [1.0]); want = np.array([-.1, -3.0103, -100, -pub[3]]); slope = np.array([1.5, 10, 130, 60])  # dB per kHz
    for N in near:
        for A in As:
            for c in cuts:
                err = np.abs(level_fir(kaiser(N, A, c), w) - want) / slope      # distance along the frequency axis, kHz
                found.append((err.max(), N, A, c))
    for e, N, A, c in sorted(found)[:4]:
        print(f'  Kaiser sinc, {N} taps, {A} dB, -6 dB at {c:.4f} x Nyquist: within {1e3 * e:.0f} Hz on all four')
