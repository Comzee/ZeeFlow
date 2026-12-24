# SPDX-License-Identifier: MIT
"""Albrecht's PTB catalog of >6000 cosine-sum windows (2012) as sinc windows (topic 02, computed here).
Parses the coefficient tables (chapter 3) from the catalog's text (pdftotext -layout), keeps windows with PSL
between -170 and -330 dB, computes the large-N D(A) of each with winlaw.tail, and prints the best cosine-sum window
for each A against Kaiser/DPSS, plus HFT248D's catalog neighbours.
Usage: python3 albrecht_catalog.py <catalog.txt>"""
import re
import sys
import numpy as np
txt = sys.argv[1]
sys.argv = [sys.argv[0], "1024", "512"]
import winlaw as W

lines = open(txt, encoding="utf-8").read().replace("\u2212", "-").splitlines()
wins = {}
i = 0
while i < len(lines):
    L = lines[i]
    if L.startswith("Coeff.") and "Window w-" in L:
        heads = [(m.start(), m.group(1)) for m in re.finditer(r"Window (w-\d\d-\d\d-\d{5})", L)]
        for _, n in heads:
            wins.setdefault(n, {})
        j = i + 1
        while j < len(lines) and re.match(r"^\s*A\d+\s", lines[j]):
            m0 = re.match(r"^\s*A(\d+)\s", lines[j])
            p = int(m0.group(1))
            for m in re.finditer(r"[-+]?\d\.\d+E[-+]\d+", lines[j]):
                pos = m.start()
                k = int(np.argmin([abs(pos - (h + 0)) for h, _ in heads]))
                wins[heads[k][1]][p] = float(m.group(0))
            j += 1
        i = j
    else:
        i += 1
print(f"# parsed {len(wins)} windows")
AS = [180, 200, 220, 240, 260, 280]
best = {A: (np.inf, None) for A in AS}
rows = []
for name, co in wins.items():
    G, Lz, psl = int(name[2:4]), int(name[5:7]), int(name[8:]) / 100
    if not (170 <= psl <= 330) or Lz > 3:
        continue
    A = [co[p] for p in range(max(co) + 1)]
    c = [(-1) ** p * a for p, a in enumerate(A)]
    w = W.cosum(c, W.M)
    b, T = W.tail(w)
    Ds = [W.Dof(b, T, a) for a in AS]
    rows.append((name, psl, Ds))
    for a, d in zip(AS, Ds):
        if d < best[a][0]:
            best[a] = (d, name)
print(f"# evaluated {len(rows)} windows with PSL 170-330 dB and L <= 3 (asymptotic decay 20..140 dB/decade)")
print("# best cosine-sum window per A (D = N*df/fs):")
for a in AS:
    print(f"   A={a}: D={best[a][0]:.2f}  {best[a][1]}")
print("# a few named windows (minimum-sidelobe neighbours of HFT248D's depth):")
for name, psl, Ds in rows:
    if name.startswith(("w-10-00", "w-11-00", "w-10-01", "w-11-01")) and int(name[8:]) % 500 < 50:
        print(f"   {name} PSL {psl:7.2f}: " + " ".join(f"{d:6.2f}" for d in Ds))
