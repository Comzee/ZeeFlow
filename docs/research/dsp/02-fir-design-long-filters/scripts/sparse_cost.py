# SPDX-License-Identifier: MIT
"""Arithmetic of the ways to realise one 260 dB transition (computed here): direct, IFIR, FRM of
1..4 stages, x2 multistage, FFT.  D-law lengths (Kaiser, D(A) from ultra_limit).  Usage: python3 sparse_cost.py"""
import numpy as np
from ultra_limit import Fam
D = Fam(1.0).D(260.0)[0]
FS, FI, L = 705600.0, 44100.0, 16
print(f"# 260 dB Kaiser, D = {D:.3f}; output 705.6 kHz from 44.1 kHz; multiplies per output sample (no symmetry used)")
for name, df, fp, fst in (("a 14.64-Hz transition", 14.64, 21017.68, 21032.32), ("C1, 1033 Hz", 1033.0, 21017.0, 22050.0)):
    d = df / FS
    N = D / d
    print(f"## {name}: direct length {N:,.0f} taps; polyphase {N/L:,.0f} per output sample; latency {N/2/FS*1e3:.2f} ms")
    # IFIR at the output rate: G(z^M) I(z); I must stop the image at 1/M - fst with passband fp
    best = min((D / d / M + D / (1 / M - (fp + fst) / FS), M) for M in range(2, 33) if 1 / M - (fp + fst) / FS > 0)
    print(f"   IFIR (model + image suppressor): best stretch M = {best[1]}, {best[0]:,.0f} non-zero taps")
    # FRM, K stages: stretches optimised numerically; masks each have transition 1/(2 M)
    def frm(ms):
        # nested: overall stretch product prod; masks at level i work at stretch of outer levels
        tot = 0; outer = 1.0; dd = d
        for m in ms:
            tot += 2 * D * 2 * m; dd = dd * m
        return tot + D / dd
    for K in range(1, 5):
        m = (1 / d) ** (1 / (K + 1)) * 2 ** (-1 / (K + 1)) / 2 ** 0
        from scipy.optimize import minimize
        r = minimize(lambda q: frm(np.exp(q)), np.full(K, np.log(max(m, 2))), method="Nelder-Mead", options={"maxiter": 4000})
        ms = np.exp(r.x)
        extra = sum(2 * D * mm * np.prod(ms[:i]) for i, mm in enumerate(ms))
        print(f"   FRM {K} stage(s): stretches {', '.join(f'{v:.0f}' for v in ms)}; {r.fun:,.0f} non-zero taps "
              f"({N/r.fun:.0f}x fewer than direct, {r.fun/(N/L):.2f} of the polyphase count)")
    # multistage x2 x2 x2 x2
    tot = 0; lat = 0; s = []
    fr = FI
    for i in range(4):
        fr *= 2
        stop = fst if i == 0 else fr / 2 - fst
        Ni = D * fr / (stop - fp)
        s.append(Ni); tot += Ni / 2 * fr / FS; lat += Ni / 2 / fr
    print(f"   x2 cascade: stage lengths {', '.join(f'{v:,.0f}' for v in s)}; {tot:,.1f} multiplies per output sample; latency "
          f"{lat*1e3:.2f} ms")
    # overlap-save FFT, spectral replication: input FFT of size n, output of size 16 n
    b = None
    for p in range(10, 26):
        nf = 2 ** p; blk = nf - N
        if blk <= 0: continue
        fl = (2.5 * nf / L * (p - 4) + 2.5 * nf * p + 6 * nf / 2) / blk
        if b is None or fl < b[0]: b = (fl, p)
    print(f"   overlap-save FFT (2^{b[1]} points): about {b[0]:.0f} floating-point operations per output sample")
