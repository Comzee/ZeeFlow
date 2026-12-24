# SPDX-License-Identifier: MIT
"""Kaiser window as a sinc window at extreme attenuation (topic 02, computed here).

Continuous Kaiser window w(t) = I0(beta sqrt(1-(2t/N)^2))/I0(beta).  Its transform in bins b, over N, is
sinh(sqrt(beta^2 - pi^2 b^2)) / (sqrt(beta^2 - pi^2 b^2) I0(beta)).  The windowed-sinc error b bins from the cutoff
is T(b) = int_b^inf (that) db.  For b > beta/pi substitute x = sqrt(pi^2 u^2 - beta^2):
    T(b) = 1/(pi I0(beta)) * int_{x_b}^inf sin(x) / sqrt(x^2 + beta^2) dx
and int_0^inf sin(x)/sqrt(x^2+beta^2) dx = (pi/2)(I0(beta) - L0(beta)) (L0 = modified Struve), so T is exact with one
finite quadrature.  Asymptotically |T(b)| <= ~ 1/(pi^2 b I0(beta)) (envelope).  Part 1 checks the envelope against
the exact T; part 2 uses the envelope to give D(A) up to 1500 dB, maximising over beta.
Usage: python3 kaiser_mp.py"""
import mpmath as mp

mp.mp.dps = 40


def T(b, beta):
    beta = mp.mpf(beta)
    xb = mp.sqrt((mp.pi * b) ** 2 - beta ** 2)
    full = mp.pi / 2 * (mp.besseli(0, beta) - mp.struvel(0, beta))
    part = mp.quad(lambda x: mp.sin(x) / mp.sqrt(x * x + beta * beta), mp.linspace(0, xb, int(xb / 3) + 2))
    return (full - part) / (mp.pi * mp.besseli(0, beta))


def env(b, beta):
    return 1 / (mp.pi ** 2 * b * mp.besseli(0, beta))


print("# part 1: exact max|T| over [b, b+2] vs the envelope 1/(pi^2 b I0(beta))")
for beta, db in ((21.3, 0.5), (21.3, 2.0), (60, 0.5), (60, 3.0), (136, 1.0)):
    b = beta / mp.pi + db
    m = max(abs(T(b + 2 * k / 16, beta)) for k in range(17))
    print(f"  beta={beta:6.1f} b={float(b):8.3f}: exact max {float(-20*mp.log10(m)):9.2f} dB,"
          f" envelope {float(-20*mp.log10(env(b, beta))):9.2f} dB")

print("# part 2: best D for attenuation A using the envelope with the edge at b >= beta/pi + 0.5")
print("#    A(dB)   D(best)   beta    Kaiser law (A-7.95)/14.36   asymptote A/13.64")
for A in (200, 260, 400, 644, 770, 1000, 1246, 1541):
    best = None
    # for each beta, the edge b solving env(b)=delta, constrained b >= beta/pi + 0.5
    for k in range(1, 4000):
        beta = mp.mpf(k) / 20
        # env(b) = 1/(pi^2 b I0) = delta -> b = 1/(pi^2 I0 delta)
        b = 10 ** (mp.mpf(A) / 20) / (mp.pi ** 2 * mp.besseli(0, beta))
        b = max(b, beta / mp.pi + 0.5)
        if best is None or b < best[0]:
            best = (b, beta)
    b, beta = best
    print(f"  {A:6d}  {float(2*b):8.2f}  {float(beta):7.2f}   {(A-7.95)/14.36:8.2f}   {A/13.64:8.2f}")
