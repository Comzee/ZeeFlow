# SPDX-License-Identifier: MIT
"""The leaning filter: how much of the minimum phase, how much room, and which phase recipe. 2x stage of the plain FIR."""
import numpy as np
L, SPAN, CUT, A = 2, 133, .9535, 170
# SOURCE: common | Kaiser-windowed sinc; length, cut and depth as in src/plain.rs
def lowpass():
    n = np.arange(SPAN * L + 1) - SPAN * L / 2; h = np.sinc(CUT / L * n) * np.kaiser(len(n), .1102 * (A - 8.7)); return h / h.sum()
# SOURCE: common | minimum phase from the folded real cepstrum; blend and origins as in src/plain.rs
def lean(h, share, lead, tail, signed, floor=-200, over=16):
    half = len(h) // 2; pre = round(lead * half); n = pre + round(tail * half) + 1; M = 1 << int(np.ceil(np.log2(over * n)))
    a = np.fft.rfft(np.roll(np.pad(h, (0, M - len(h))), -half)).real
    c = np.fft.irfft(.5 * np.log(a * a + 10 ** (floor / 10)), M); c[1:M // 2] *= 2; c[M // 2 + 1:] = 0
    w = 2 * np.pi * np.arange(M // 2 + 1) / M
    y = np.fft.irfft((a if signed else abs(a)) * np.exp(1j * (share * np.fft.rfft(c).imag - w * pre)), M)[:n]; return y / y.sum()
def look(h):
    M = 1 << 17; H = np.fft.rfft(h, M); f = np.arange(len(H)) * 88.2 / M; d = 20 * np.log10(abs(H) + 1e-300); p = np.argmax(h); y = h / h[p]
    b, e = p - np.argmax(y[p::-1] < 0), p + np.argmax(y[p:] < 0); gd = (np.fft.rfft(h * np.arange(len(h)), M) / H).real - p
    r = lambda q: (lambda i: f'{max(0, b - i[0]) / 88.2:.2f}/{(i[-1] - e) / 88.2:.2f}')(np.nonzero(abs(y) > 10 ** (-q / 20))[0])
    g = [gd[np.argmin(abs(f - k))] / .0882 for k in (1, 10, 20)]
    return f'stopband {-d[f > 23.2].max():6.1f} dB | ringing before/after ms at -60 {r(60)}, -100 {r(100)}, -140 {r(140)} | delay at 1/10/20 kHz {g[0]:.1f} {g[1]:.1f} {g[2]:.1f} us'
h = lowpass()
# SOURCE: public | Sautium, HQPlayer atlas, dataset hqp-atlas v1, 2026-11-19, https://sautium.net/hqplayer/atlas/
print('PUBLISHED: images 147.2 dB | 0.6/0.9, 1.0/1.3, 1.4/1.6 | -6.3 -1.4 77.7 us')
print('1. Share of the minimum phase'); [print(f'  {s:.2f}: {look(lean(h, s, 1.3, 1.5, False))}') for s in (0, .1, .2, .3, .5, .7)]
print('2. Does the blend need the signed amplitude, which has no corners at the stopband zeros? Hardly: the crate uses the magnitude')
for share in (.2, .5):
    for signed in (False, True): print(f"  {share} {'signed   ' if signed else 'magnitude'}: {look(lean(h, share, 1.3, 1.5, signed))}")
print('3. Room before and after the centre, in halves of the original length')
for lead, tail in ((.8, 1.2), (1, 1.2), (1.1, 1.3), (1.2, 1.4), (1.3, 1.5), (1.5, 1.7)): print(f'  {lead}/{tail}: {look(lean(h, .2, lead, tail, False))}')
print('4. Minimum phase, original length: floor of the logarithm and transform length')
for floor, over in ((-160, 16), (-180, 16), (-200, 4), (-200, 16), (-200, 64), (-220, 16), (-220, 64)):
    y = lean(h, 1, 0, 2, False, floor, over)[:len(h)]; print(f'  floor {floor} dB, {over:2d} x: {look(y)}')
