# SPDX-License-Identifier: MIT
"""Recount of the blind filter and ripple tests in Audio Science Review thread 72721 (Sep-Oct 2026).
Counts are the scores posted in the thread (pages 29-35). Exact one-sided binomial against 0.5. Standard library only."""
from math import comb, log10


def p1(k, n):
    return sum(comb(n, i) for i in range(k, n + 1)) / 2 ** n


def ci(k, n, a=0.05):
    """Clopper-Pearson by bisection."""
    def tail(p, lo):
        r = range(k, n + 1) if lo else range(0, k + 1)
        return sum(comb(n, i) * p ** i * (1 - p) ** (n - i) for i in r)
    out = []
    for lo in (True, False):
        a0, b0 = 0.0, 1.0
        for _ in range(60):
            m = (a0 + b0) / 2
            if (tail(m, lo) < a / 2) == lo:
                a0 = m
            else:
                b0 = m
        out.append(100 * a0)
    return out


def fisher(a, n1, b, n2):
    """One-sided: rate 1 above rate 2."""
    k = a + b
    return sum(comb(n1, i) * comb(n2, k - i) for i in range(a, min(k, n1) + 1)) / comb(n1 + n2, k)


sets = {
    "SET 1 (21 Sep), each against the unfiltered 96/24 original": {
        "apamwdsaz: bit-identical control": [("RandomEar", 11, 16)],
        "pawbdkxmcw: positive control, +-1 dB ripple, 20 kHz": [("pma", 38, 48), ("Thomas_A", 21, 30), ("RandomEar", 16, 16)],
        "cahadwlas: 20 kHz, ripple 1e-4 dB": [("Thomas_A", 16, 20), ("RandomEar", 6, 16)],
        "drvabdeal: 20 kHz, ripple 1e-4 dB": [("Thomas_A", 15, 30), ("RandomEar", 8, 16)],
    },
    "SET 2 (26 Sep), low ripple": {
        "rebkaldc: one of four": [("Thomas_A", 11, 16)],
        "psxbvwg: 11 kHz, sharp (pma's own file)": [("pma", 10, 12), ("Thomas_A", 16, 16)],
    },
    "EARLIER SET, 20 kHz brickwall (F4)": {"F4": [("RandomEar", 19, 32)]},
    "RIPPLE ONLY (pkane, 15 Oct), 3 kHz period": {
        "1 dB, music": [("RandomEar", 14, 16)],
        "1 dB, white noise": [("Thomas_A", 15, 20)],
        "0.5 dB, music": [("pma", 12, 16), ("pjug", 12, 16), ("RandomEar", 27, 40)],
    },
}
for s, files in sets.items():
    print(s)
    for f, rows in files.items():
        for who, k, n in rows:
            print(f"   {f:52s} {who:10s} {k:3d}/{n:<3d} {100*k/n:5.1f} %  p = {p1(k, n):.2g}")
        if len(rows) > 1:
            k, n = sum(r[1] for r in rows), sum(r[2] for r in rows)
            lo, hi = ci(k, n)
            print(f"   {'':52s} {'together':10s} {k:3d}/{n:<3d} {100*k/n:5.1f} % [{lo:.0f}, {hi:.0f}]  p = {p1(k, n):.2g}")
k, n = 16 + 6 + 15 + 8, 20 + 16 + 30 + 16
lo, hi = ci(k, n)
print(f"\nBoth low-ripple 20 kHz filters together: {k}/{n} = {100*k/n:.1f} % [{lo:.0f}, {hi:.0f}], p = {p1(k, n):.2g}")
print(f"Thomas_A's 16/20, corrected for the four files tried: p = {min(1, 4*p1(16, 20)):.3f}")
print(f"Thomas_A, one low-ripple filter against the other (16/20 v 15/30), Fisher one-sided p = {fisher(16, 20, 15, 30):.3f}")
print(f"Both listeners, same comparison (22/36 v 23/46), Fisher one-sided p = {fisher(22, 36, 23, 46):.2f}")
for n in (16, 36):
    c = next(k for k in range(n + 1) if p1(k, n) <= 0.05)
    for q in (0.6, 0.7):
        pw = sum(comb(n, i) * q ** i * (1 - q) ** (n - i) for i in range(c, n + 1))
        print(f"Power of {n} trials (needs {c}) for a true {100*q:.0f} %: {100*pw:.0f} %")
print("\nEcho pair of a +-d dB cosine ripple (each echo; a single echo with the same peaks is 6 dB higher):")
for d in (0.0001, 0.02, 0.1, 0.5, 1.0):
    e = 20 * log10((10 ** (d / 20) - 1) / 2)
    print(f"   +-{d} dB: {e:.1f} dB each, single-echo equivalent {e + 6.02:.1f} dB")
print("   period 3 kHz: echoes at +-0.33 ms")
