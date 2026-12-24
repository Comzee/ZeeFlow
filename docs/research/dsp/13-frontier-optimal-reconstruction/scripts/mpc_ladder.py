# SPDX-License-Identifier: MIT
"""Look-ahead (model-predictive) noise shaping against a plain error-feedback shaper, on a uniform
quantiser and on a mismatched binary ladder whose real output levels are known to the shaper.

Formulation (Quevedo-Goodwin): the error-feedback shaper with NTF(z) = 1 + sum c_k z^-k is horizon-1 MPC
that minimises r_n^2 = (y_n - u_n - d_n)^2 and feeds back q_n = y_n - u_n, so e = y - x = NTF * q.
Horizon h minimises sum_{j<h} r_{n+j}^2 over y_n..y_{n+h-1} (tree search, K nearest real output levels
per node) and applies y_n. (A first version minimised q^2: the search then undid the TPDF dither and
showed a spurious 5 dB 'gain', the dithered-to-undithered difference.)

Ladder: 8 bits, binary weights w_i = 2^i (1 + eps_i), eps_i ~ N(0, SIGMA), offset binary around mid-scale.
'naive' rounds to the nominal code and the ladder outputs its real level; 'aware' picks codes by real level.
Metric: in-band (0-20 kHz) error power of y - x, dB re a full-scale sine, at fs = 705.6 kHz.
Run: python3 mpc_ladder.py  (small: 2^16 samples, about a minute)
"""
import numpy as np

FS = 705600.0
N = 1 << 16
BITS = 8
SIGMA = 0.003
K = 4
NTF = np.array([1.0, -3.0, 3.0, -1.0])           # (1 - z^-1)^3
NTF_SOFT = np.poly([0.97, 0.97, 0.97])           # zeros pulled inside: (1 - 0.97 z^-1)^3
rng = np.random.default_rng(7)

def ladder_levels(eps):
    codes = np.arange(1 << BITS)
    bits = (codes[:, None] >> np.arange(BITS)) & 1
    w = (2.0 ** np.arange(BITS)) * (1 + eps)
    lev = bits @ w
    nominal_mid = (2 ** BITS - 1) / 2.0
    return codes, lev - nominal_mid          # in LSB units, centred

def run(x, d, levels, ntf, horizon, aware):
    c = ntf[1:]
    p = len(c)
    order = np.argsort(levels)
    sl = levels[order]
    nominal = np.arange(1 << BITS) - (2 ** BITS - 1) / 2.0
    qhist = np.zeros(p)                       # q_{n-1}, q_{n-2}, ...
    y = np.empty(len(x))
    for n in range(len(x)):
        if horizon == 1 or not aware:
            u = x[n] + c @ qhist
            if aware:
                i = np.searchsorted(sl, u + d[n])
                cand = sl[max(i - 1, 0):i + 1]
                yn = cand[np.argmin(np.abs(cand - (u + d[n])))]
                qn = yn - u
            else:
                code = int(np.clip(np.round(u + d[n] + (2 ** BITS - 1) / 2.0), 0, 2 ** BITS - 1))
                qn = nominal[code] - u            # the loop sees the nominal level
                yn = levels[code]                 # the ladder emits the real one
        else:
            # tree search over horizon steps, K nearest real levels per node
            hist = qhist[None, :]
            cost = np.zeros(1)
            first = None
            for j in range(horizon):
                if n + j >= len(x):
                    break
                u = x[n + j] + hist @ c
                t = u + d[n + j]
                i = np.searchsorted(sl, t)
                lo = np.clip(i[:, None] + np.arange(-K // 2, K // 2)[None, :], 0, len(sl) - 1)
                yc = sl[lo]                                   # (nodes, K)
                qc = yc - u[:, None]                          # fed back (includes the dither)
                rc = yc - t[:, None]                          # the quantiser's own error: what is minimised
                cost = (cost[:, None] + rc ** 2).ravel()
                hist = np.concatenate([qc.reshape(-1, 1), np.repeat(hist, K, axis=0)[:, :-1]], axis=1)
                if first is None:
                    first = yc.ravel()
                else:
                    first = np.repeat(first, K)
            best = np.argmin(cost)
            yn = first[best]
            u = x[n] + c @ qhist
            qn = yn - u
        y[n] = yn
        qhist = np.concatenate([[qn], qhist[:-1]])
    return y

def inband_db(err):
    win = np.blackman(len(err))
    spec = np.abs(np.fft.rfft(err * win)) ** 2
    f = np.fft.rfftfreq(len(err), 1 / FS)
    p_in = spec[f <= 20000].sum()
    # same window applied to a full-scale sine (peak = half range) as the reference
    a = (2 ** BITS) / 2.0
    ref = np.abs(np.fft.rfft(a * np.sin(2 * np.pi * 1000.0 * np.arange(len(err)) / FS) * win)) ** 2
    return 10 * np.log10(p_in / ref.sum())

t = np.arange(N) / FS
amp = 0.5 * (2 ** BITS) / 2.0                   # -6 dBFS
x = amp * np.sin(2 * np.pi * 997.0 * t)
d = rng.uniform(-0.5, 0.5, N) + rng.uniform(-0.5, 0.5, N)   # TPDF, 1 LSB nominal
eps = rng.normal(0.0, SIGMA, BITS)
_, lev_ideal = ladder_levels(np.zeros(BITS))
_, lev_mis = ladder_levels(eps)
print(f"8-bit ladder, sigma {SIGMA}; MSB error {lev_mis[128]-lev_mis[127]-1:+.3f} LSB at mid-scale step")
cases = [("uniform", lev_ideal, False, 1), ("uniform", lev_ideal, True, 1), ("uniform", lev_ideal, True, 2),
         ("uniform", lev_ideal, True, 3), ("mismatched", lev_mis, False, 1), ("mismatched", lev_mis, True, 1),
         ("mismatched", lev_mis, True, 2), ("mismatched", lev_mis, True, 3)]
for dname, dd in (("TPDF dither", d), ("no dither", np.zeros(N))):
    print(f"\nNTF (1-z^-1)^3, {dname}: in-band (0-20 kHz) error of y - x, dB re full-scale sine")
    for lab, lev, aware, h in cases:
        y = run(x, dd, lev, NTF, h, aware)
        mode = "aware" if aware else "naive"
        print(f"  {lab:10s} {mode:5s} horizon {h}:  {inband_db(y - x):7.1f} dB   (max |y| {np.max(np.abs(y)):.1f} LSB)")
