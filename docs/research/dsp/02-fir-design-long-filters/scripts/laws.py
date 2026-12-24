# SPDX-License-Identifier: MIT
"""Tap-count laws against exact values (topic 02, computed here).  D = N*df/fs, delta_p = delta_s unless noted.
Exact references: Kaiser and DPSS from ultra_limit.py (solved to 1e-4 in D), HFT248D from winlaw.py; minimax from the
theorem of Fuchs / Shen-Strang / Eremenko-Yuditskii, delta = exp(-pi D/2)/(pi sqrt D), checked by remez_quad.py.
Second table: the finite-N theorem (Eremenko-Yuditskii 2007 Thm 1) against the quad-precision Remez, cutoff fs/4.
Usage: python3 laws.py"""
import math

kais = {80: 5.0166, 100: 6.4197, 120: 7.8308, 140: 9.2489, 160: 10.6726, 180: 12.1009, 200: 13.5329, 220: 14.9680,
        240: 16.4057, 260: 17.8456}
dpss = {80: 4.8701, 100: 6.2890, 120: 7.7161, 140: 9.1341, 160: 10.5495, 180: 11.9639, 200: 13.3807, 220: 14.8461,
        240: 16.2537, 260: 17.6094}
hft = {80: 14.67, 100: 16.21, 120: 17.48, 140: 18.52, 160: 19.39, 180: 20.11, 200: 20.69, 220: 21.15, 240: 21.49,
       260: 21.71}


def depth(D):
    """minimax attenuation in dB at transition factor D, N -> infinity"""
    return 20 * math.log10(math.e) * math.pi * D / 2 + 20 * math.log10(math.pi * math.sqrt(D))


def minimax(A):
    lo, hi = 0.1, 500.0
    for _ in range(80):
        m = (lo + hi) / 2
        lo, hi = (m, hi) if depth(m) < A else (lo, m)
    return lo


def finite(D, N):
    """Eremenko-Yuditskii: best odd polynomial of degree 2m+1 to sgn x on a <= |x| <= 1; delta = L/2"""
    a, m = math.sin(math.pi * D / N), ((N - 1) // 2 - 1) // 2
    return -20 * (math.log10((1 - a) / math.sqrt(math.pi * a)) + m * math.log10((1 - a) / (1 + a))
                  - 0.5 * math.log10(m) - math.log10(2))


def herrmann(dp, ds):
    Lp, Ls = math.log10(dp), math.log10(ds)
    return (0.005309 * Lp**2 + 0.07114 * Lp - 0.4761) * Ls - (0.00266 * Lp**2 + 0.5941 * Lp + 0.4278)


print("#   A  | Kaiser-window (A-7.95)/14.36 | best Kaiser | DPSS | Kaiser-equiripple (A-13)/14.6 | minimax (theorem) |"
      " Ichige | Bellanger | Herrmann | harris A/22 | HFT248D")
for A in (80, 100, 120, 140, 160, 180, 200, 220, 240, 260):
    d = 10 ** (-A / 20)
    bel = 2 / 3 * math.log10(1 / (10 * d * d))
    print(f"{A:5d} | {(A-7.95)/14.36:7.2f} | {kais[A]:6.2f} | {dpss[A]:6.2f} | {(A-13)/14.6:7.2f} | {minimax(A):7.2f} | {1.101*(-math.log10(2*d))**1.1:6.2f} |"
          f" {bel:7.2f} | {herrmann(d, d):7.2f} | {A/22:6.2f} | {hft[A]:6.2f}")
print("# relaxed passband: delta_p = 1e-7, 1e-5 with delta_s at A; Kaiser equiripple estimate and Herrmann, Bellanger")
for A in (140, 200, 260):
    ds = 10 ** (-A / 20)
    for dp in (1e-7, 1e-5):
        ke = (-20 * math.log10(math.sqrt(dp * ds)) - 13) / 14.6
        print(f"  A={A} dp={dp:g}: Kaiser-est {ke:6.2f}  Herrmann {herrmann(dp, ds):6.2f}  Bellanger "
              f"{2/3*math.log10(1/(10*dp*ds)):6.2f}")
print("# what N = 1,048,559 buys at 705.6k (bin 0.67292 Hz) and N = 1,048,559 at 768k (bin 0.73243 Hz): df = D*bin")
b1, b2 = 705600 / 1048559, 768000 / 1048559
for A in (100, 140, 200, 260):
    k = kais[A]; h = hft[A]; m = minimax(A); r = ((A + 140) / 2 - 13) / 14.6
    print(f"  A={A}: HFT248D {h*b1:6.2f} Hz | Kaiser {k*b1:6.2f} | minimax {m*b1:6.2f} | minimax dp=1e-7 "
          f"{r*b1:6.2f} | (48k family: HFT248D {h*b2:6.2f}, Kaiser {k*b2:6.2f})")
print("# finite N, cutoff fs/4: theorem against quad-precision Remez (remez_quad.py; N = 201 from remez_mp.py), dB")
for N, D, r in ((201, 13, 197.36), (201, 17, 253.82), (401, 4, 70.586), (401, 12, 183.717), (401, 19, 281.217),
                (1601, 8, 128.223), (1601, 14, 212.242), (1601, 19, 281.714), (6401, 14, 212.491), (6401, 18, 268.181)):
    print(f"  N={N:5d} D={D:3d}: Remez {r:8.3f}  theorem at N {finite(D, N):8.3f}  limit N->inf {depth(D):8.3f}")
print("# Zahradnik-Vlcek-Simak closed-form half-bands: published depth against the best possible at their N and edges")
for N, D, r in ((159, 159 * 0.0498, 120.91), (207, 207 * 0.0248, 81.23)):
    print(f"  N={N}: D={D:.3f} published {r} dB, minimax {finite(D, N):.2f} dB")
