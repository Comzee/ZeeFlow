# SPDX-License-Identifier: MIT
"""Study 11. The published widths to four digits, and the cuts as fractions.

Every published edge is Phi((cut - f) / w) with w = 1 / (pi sigma). The same filter, printed at 16 and at 8 times the source
rate, has slightly different widths. A window that covers S source samples, less one output tap, explains it:

    sigma = (S - 2 / density) / (2 E)          E: standard deviations from the middle to the end

For S this script tries round numbers of samples and lets E follow. Data: the table of study 1 (HQPlayer atlas v1, CC BY 4.0).
Run: python3 -I 11_window_law.py
"""
import contextlib, io, math, os, runpy
from scipy.special import ndtri

with contextlib.redirect_stdout(io.StringIO()):
    PRINTED = runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), "01_atlas_fit.py"))["PRINTED"]
Z = [ndtri(10 ** (-a / 20)) for a in (0.1, 3, 100)]
RATES = (44.1, 48, 88.2, 96)
# (name, sources, cut, span, ends): what the code has
CODE = [("bell-short", (0, 1, 2, 3), 1 - 41 / 882, 128, 5.7591), ("bell-medium", (0, 1, 2, 3), 1 - 41 / 588, 256, 5.7369), ("bell-long", (0, 1, 2, 3), 1 - 41 / 588, 512, 8.0154),
        ("bell-xlong-low", (0, 1, 2, 3), 1 - 41 / 588, 4096, 8.0), ("bell-xlong-full", (0, 1, 2, 3), 1 - 41 / 3528, 4096, 8.0), ("bell-gentle-linear", (0, 1, 2, 3), 27 / 32, 256, 7.843),
        ("bell-half", (0, 1, 2, 3), 1.0, 448, 7.947), ("bell-half-short", (0, 1, 2, 3), 1.0, 192, 5.0262), ("bell-clean", (0, 1), 0.88, 160, 6.3873), ("bell-clean", (2, 3), 0.72502, 80, 6.4245)]


def misses(name, sources, cut, sigma):
    """Hz between each printed edge and ours; `sigma` is a function of the density."""
    out = []
    for i in sources:
        nyquist = RATES[i] / 2
        for level, z in enumerate(Z):
            out.append(1000 * (nyquist * (cut - z / (math.pi * sigma(16 if i < 2 else 8))) - PRINTED[name][level][i]))
    return out


worst = lambda m: max(map(abs, m))
print("Largest difference from the printed edges, Hz (they are rounded to 1 Hz, so 0.5 is a perfect fit)")
print(f"{'filter':20}{'cut':>9}{'span':>6}{'ends':>8} | {'as built':>9} | {'one width for both densities, the best':>39} | the 41 parts of 441 between 20 and 22.05 kHz")
for name, sources, cut, span, ends in CODE:
    law = misses(name, sources, cut, lambda d: (span - 2 / d) / (2 * ends))
    middle = (span - 2 / 11) / (2 * ends)
    flat = min(worst(misses(name, sources, cut, lambda d: middle * (1 + k * 1e-5))) for k in range(-150, 151))
    share = (1 - cut) * 441 / 41
    print(f"{name:20}{cut:9.6f}{span:6}{ends:8.4f} | {worst(law):9.2f} | {flat:39.2f} | cut {share:.4f} of the way down")
print("\nWhich span fits, for the filters whose width changes enough to tell: largest difference in Hz with the best end for each span")
for name, sources, cut, span, ends in CODE:
    if name in ("bell-short", "bell-clean") and len(sources) == 4 or name == "bell-half-short":
        row = []
        for s in (span // 4, span // 2, span * 3 // 4, span, span * 3 // 2, span * 2, span * 4):
            best = min(worst(misses(name, sources, cut, lambda d: (s - 2 / d) / (2 * ends * s / span * (1 + k * 2e-5)))) for k in range(-300, 301))
            row.append(f"{s}: {best:.2f}")
        print(f"  {name:18}", ", ".join(row))
