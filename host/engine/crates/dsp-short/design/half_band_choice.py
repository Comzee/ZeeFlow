# SPDX-License-Identifier: MIT
"""How the lengths and depths in src/half_band.rs were chosen, and what other windows would give.
Run: python3 half_band_choice.py > half_band_choice.out
"""
import numpy as np
from scipy.signal.windows import dpss
from scipy.special import i0
from printed import figures, PRINTED

CHOSEN = {'half-band-34': (17, 100), 'half-band-64': (32, 133), 'half-band-128': (64, 158), 'half-band-248': (124, 192), 'half-band-256': (128, 203)}

def beta(depth_db):
    """SOURCE: public | docs/research, window method: the beta whose window is this deep"""
    d = depth_db / 20 * np.log(10); b = d
    for _ in range(60): b = d + np.log(2 / (np.pi * np.sqrt(2 * b / np.pi)))
    return b

def windowed(window, width, up):
    n = np.arange(-width * up + 1, width * up); h = np.sinc(n / up) * window(n / (width * up))
    return h * up / h.sum()

def kaiser(depth): b = beta(depth); return lambda x: i0(b * np.sqrt(1 - x * x)) / i0(b)
def slepian(depth): return lambda x: dpss(len(x), beta(depth) / np.pi)

def margins(name, make):
    """Smallest margin over the four rate pairs for each printed figure; positive = as good or better.
    Hz for the frequencies, dB, and ms for ringing (printed to 0.1 ms, so half a unit is allowed)."""
    worst = {}
    for source, p in PRINTED[name].items():
        up = 16 if source < 50000 else 8; r = figures(make(up), up, source, 0)
        m = {'-0.1dB': r['f01'] - 1e3 * p[0], '-3dB': r['f3'] - 1e3 * p[1], '100dB': 1e3 * p[3] - r['f100'], 'images': r['image'] - p[5],
             'ring60': p[8] + .05 - r['pre60'], 'ring100': p[9] + .05 - r['pre100'], 'ring140': p[10] + .05 - r['pre140']}
        for k, v in m.items(): worst[k] = min(worst.get(k, 1e9), v)
    return worst

def show(label, m): print(f'{label:26s}' + ' '.join(f"{k} {v:+8.3f}" for k, v in m.items()) + ('' if min(m.values()) >= 0 else '   short of a printed figure'))

print('Smallest margin over 44.1, 48, 88.2 and 96 kHz against the printed figures (Hz, Hz, Hz, dB, ms, ms, ms)')
for name, (width, depth) in CHOSEN.items():
    print(f'\n{name}: beta {beta(depth):.3f}')
    show(f' {width}, {depth} dB (chosen)', margins(name, lambda up: windowed(kaiser(depth), width, up)))
    for w, d in ((width, depth - 6), (width, depth + 6), (width - max(1, width // 16), depth)):
        show(f' {w}, {d} dB', margins(name, lambda up: windowed(kaiser(d), w, up)))
    show(f' {width}, Slepian, same width', margins(name, lambda up: windowed(slepian(depth), width, up)))
