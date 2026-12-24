# SPDX-License-Identifier: MIT
"""Checks on Jackson, Capp and Stuart 2014 (AES 9174) from the paper's own numbers and figure.

1. Scores per condition, read from the vector drawing of Fig. 4 (PDF coordinates: 50 % at 313.6, 100 % at 486.4 pt), and exact
   binomial tests against 50 % with Holm's correction for six tests.
2. Which null value reproduces the t statistics of Table 2 (16 blocks of 10 trials per condition, one-sided, 15 df).
3. Main effects over all 960 trials; the post-hoc tests of section 3.2 against the paper's own least significant differences.
4. How surprising the best and the worst of 17 music sections are if all sections are equal.
5. The filters rebuilt from their specification (equiripple, 192 kHz): ripple, tail level, in-band echo; beside this project's
   right-sized filter C1 (12,207 taps at 705.6 kHz, Kaiser) and an ideal 21.025 kHz sinc.
"""
import random
from math import comb, log10, pi, sqrt
import numpy as np
from scipy import signal, stats

db = lambda x: 20 * log10(abs(x))
pct = lambda x: 50 + (x - 313.59) / ((486.39 - 313.59) / 50)
tail = lambda k, n, p=0.5: sum(comb(n, i) * p**i * (1 - p)**(n - i) for i in range(k, n + 1))

print("1-2. Fig. 4 and Table 2")
# condition: (mark or bar centre, bar high, bar low) in pt; bar of condition 1 read from the 260 dpi rendering (4.21 points)
bars = {2: (366.00, 334.69), 3: (365.30, 335.39), 4: (365.69, 330.59), 5: (370.80, 338.50), 6: (368.09, 341.19)}
table2 = {1: (2.49, .012), 2: (1.92, .037), 3: (2.00, .032), 4: (1.58, .067), 5: (2.12, .025), 6: (2.55, .011)}
name = {1: "44.1k filter, 24 bit", 2: "44.1k, 16 bit no dither", 3: "44.1k, 16 bit RPDF", 4: "48k filter, 24 bit",
        5: "48k, 16 bit no dither", 6: "48k, 16 bit RPDF"}
m, se = {1: pct(356.80)}, {1: 4.21}
for c, (hi, lo) in bars.items():
    m[c], se[c] = pct((hi + lo) / 2), (hi - lo) / 2 / 3.456
k = {c: round(m[c] * 1.6) for c in m}
p = {c: tail(k[c], 160) for c in k}
holm, run = {}, 0
for i, c in enumerate(sorted(p, key=p.get)):
    run = max(run, min(1, p[c] * (6 - i))); holm[c] = run
print("   cond.                      score  =k/160   SE    binomial p  Holm p   t(paper)  t vs 50   t vs 56.25 (p)   null that gives t(paper)")
for c in range(1, 7):
    t50, t56 = (m[c] - 50) / se[c], (m[c] - 56.25) / se[c]
    print(f"   {c} {name[c]:25s} {m[c]:.2f}  {k[c]:3d}   {se[c]:.2f}   {p[c]:.4f}     {holm[c]:.4f}   {table2[c][0]:.2f}      "
          f"{t50:.2f}      {t56:.2f} ({stats.t.sf(t56, 15):.3f})     {m[c] - table2[c][0] * se[c]:.2f} %")
print(f"   p from t(paper) with 15 df: {[round(float(stats.t.sf(table2[c][0], 15)), 3) for c in range(1, 7)]}")
print(f"   total {sum(k.values())}/960 = {sum(k.values())/9.6:.2f} % (Reiss 2016: 585/960 = 60.94 %)")
print(f"   binomial P(>= 90/160) = {tail(90,160):.4f}, P(>= 91/160) = {tail(91,160):.4f}  (paper: 56.25 % is the 5 % point)")

print("\n3. Main effects, all sections")
for lab, a in [("24 bit", (1, 4)), ("16 bit no dither", (2, 5)), ("16 bit RPDF", (3, 6)), ("44.1k filter", (1, 2, 3)), ("48k filter", (4, 5, 6))]:
    print(f"   {lab:18s} {sum(k[c] for c in a)}/{160*len(a)} = {sum(k[c] for c in a)/1.6/len(a):.2f} %")
print(f"   95 % interval of a difference: +-{196*sqrt(2*.6125*.3875/320):.1f} points (320 v 320), +-{196*sqrt(2*.6125*.3875/480):.1f} (480 v 480)")
print("   post hoc, sections 2, 6, 17 only (log10 percent correct):")
for a, b, la, lb, lsd in [(1.897, 1.826, "48k", "44.1k", .0621), (1.902, 1.773, "24 bit", "RPDF", .1394), (1.909, 1.773, "undithered", "RPDF", .1394),
                          (1.909, 1.902, "undithered", "24 bit", .1394)]:
    print(f"     {la} - {lb}: {a-b:+.3f} against LSD {lsd}: {'exceeds' if abs(a-b) > lsd else 'does NOT exceed'} it "
          f"(geometric means {10**a:.1f} and {10**b:.1f} %)")
d = 2 * stats.norm.ppf(.6125)
print(f"   61.25 % when X alone is judged against a known reference: d' = {d:.2f}, i.e. {100*stats.norm.cdf(d/sqrt(2)):.0f} % in 2AFC")

print("\n4. Sections: 960 trials spread at random over 17 equal sections, each 61.25 % correct (20,000 runs)")
random.seed(5); n = 20000; a = b = c_ = 0
for _ in range(n):
    cnt, ok = [0] * 17, [0] * 17
    for _ in range(960):
        j = random.randrange(17); cnt[j] += 1; ok[j] += random.random() < .6125
    r = [o / q for o, q in zip(ok, cnt)]
    a += max(r) >= .769; b += min(r) <= .455; c_ += max(r) - min(r) >= .314
print(f"   P(best >= 0.769) = {a/n:.3f}, P(worst <= 0.455) = {b/n:.3f}, P(spread >= 0.314) = {c_/n:.3f}")

print("\n5. Filters")
fs = 192000
def report(lab, h, fs, up):
    h = h / h.sum(); c = len(h) // 2; nfft = 1 << 20
    pk = abs(h).max(); out = []
    for t in (.5, 1, 2, 3.5, 5):
        i = int(round(t * 1e-3 * fs)); w = max(2, fs // 20000)
        out.append(f"{db(abs(h[c+i-w:c+i+w+1]).max()/pk):.0f}" if i + w < c else "ended")
    hz = np.zeros(nfft); hz[:len(h)] = h; hz = np.roll(hz, -c)
    H = np.fft.rfft(hz).real if len(h) % 2 else np.abs(np.fft.rfft(hz)); f = np.fft.rfftfreq(nfft, 1/fs)
    W = np.where(f < 15000, 1., np.where(f < 21000, np.cos((f-15000)/6000*pi/2)**2, 0.))
    e = np.fft.irfft((H - 1) * W); ref = np.fft.irfft(W).max(); half = e[:nfft//2]
    skip = int(.0005 * fs); i = skip + int(np.argmax(abs(half[skip:])))
    print(f"   {lab:34s} half length {1e3*c/fs:5.2f} ms; tail re peak at 0.5/1/2/3.5/5 ms: {'/'.join(out)} dB; "
          f"in-band echo {db(half[i]/ref):.0f} dB at {1e3*i/fs:.2f} ms")
for lab, taps, f1, f2 in [("Jackson 44.1k, 1629 taps", 1629, 21591, 22050), ("Jackson 48k, 1496 taps (1497 here)", 1497, 23500, 24000)]:
    dp, ds = (10**(.025/20) - 1), 10**(-90/20)
    h = signal.remez(taps, [0, f1, f2, fs/2], [1, 0], weight=[1, dp/ds], fs=fs, maxiter=200, grid_density=16)
    w, H = signal.freqz(h, worN=1 << 17, fs=fs); H = abs(H)
    print(f"   {lab}: equiripple gives +-{db(1+abs(H[w<=f1]-1).max()):.4f} dB and {db(H[w>=f2].max()):.1f} dB (paper: +-0.025, -90)")
    report(lab, h, fs, 1)
h = signal.firwin(12207, (21017 + 22050) / 2, window=("kaiser", 28.0316), fs=705600)
report("C1, 12,207 taps at 705.6k", h, 705600, 16)
print("   ideal sinc at 21.025 kHz, tail re peak at 0.5/1/2/3.5/5 ms: " + "/".join(f"{-db(2*pi*21025*t*1e-3):.0f}" for t in (.5, 1, 2, 3.5, 5)) + " dB")
