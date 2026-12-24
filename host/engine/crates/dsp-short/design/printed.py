# SPDX-License-Identifier: MIT
"""How the figures of a filter are read, and the figures printed for public filters that do the same job as ours.

SOURCE: public | reading rules: Sautium, HQPlayer atlas, Method (2026), https://sautium.net/hqplayer/atlas/method/
SOURCE: public | figures: Sautium, HQPlayer atlas, dataset hqp-atlas v1, engine 6.2.3 (2026), https://sautium.net/hqplayer/atlas/ , CC BY 4.0
Differences: we evaluate the response of the exact taps with a fine FFT; the atlas reads a 32-bit output.
"""
import numpy as np

def response(taps, up, source_hz, bin_hz=2.0):
    """Magnitude in dB re 1 kHz on a grid of at most `bin_hz`."""
    fs = source_hz * up
    n = 1 << int(np.ceil(np.log2(max(fs / bin_hz, 4 * len(taps)))))
    m = np.abs(np.fft.rfft(taps, n)) / up
    f = np.arange(len(m)) * fs / n
    ref = np.interp(1000.0, f, m)
    return f, m / ref

def db(x):
    return 20 * np.log10(np.maximum(np.abs(x), 1e-30))

def first_below(f, m, level_db, start=1000.0):
    """First frequency above `start` where the response falls under a level, straight line between bins."""
    d = db(m); i = np.flatnonzero((f > start) & (d < level_db))
    if len(i) == 0: return np.nan
    i = i[0]
    return f[i-1] + (level_db - d[i-1]) / (d[i] - d[i-1]) * (f[i] - f[i-1])

def figures(taps, up, source_hz, centre):
    f, m = response(taps, up, source_hz)
    d = db(m); nyq = source_hz / 2
    r = {'f01': first_below(f, m, -0.1), 'f3': first_below(f, m, -3.0), 'f6': first_below(f, m, -20*np.log10(2))}
    over = np.flatnonzero(d > -100.0)
    r['f100'] = f[over[-1]] if over[-1] + 1 < len(f) else np.nan
    r['nyq'] = -np.interp(nyq, f, d)
    img = f >= source_hz - 20000.0
    r['image'] = -d[img].max()
    r['stopmin'] = -d[f >= nyq].max()
    pb = (f >= 20) & (f <= min(20000.0, r['f01']))
    r['ripple'] = d[pb].max() - d[pb].min()
    r['at20k'] = np.interp(20000.0, f, d)
    # ringing: from the first / to the last sample above a level, to the main lobe (first sign change either side)
    h = np.asarray(taps); pk = int(np.argmax(np.abs(h))); a = np.abs(h) / abs(h[pk])
    s = np.sign(h[pk])
    lo = pk
    while lo > 0 and h[lo-1] * s > 0: lo -= 1
    hi = pk
    while hi + 1 < len(h) and h[hi+1] * s > 0: hi += 1
    ms = 1000.0 / (source_hz * up)
    for lv in (60, 100, 140):
        w = np.flatnonzero(a > 10 ** (-lv / 20))
        r[f'pre{lv}'] = max(0, lo - w[0]) * ms
        r[f'post{lv}'] = max(0, w[-1] - hi) * ms
    nz = np.flatnonzero(np.round(h / abs(h[pk]) * 2 ** 31 * 0.7) != 0)   # one step of the 32-bit output, about -183 dB
    r['span'] = (nz[-1] - nz[0]) / up
    r['length'] = len(h) / up
    return r

PRINTED_COLS = ('f01', 'f3', 'f6', 'f100', 'nyq', 'image', 'ripple', 'at20k', 'ring60', 'ring100', 'ring140', 'span')
PRINTED = {  # kHz, kHz, kHz, kHz, dB, dB, dB, dB, ms, ms, ms, source samples
 # The third figure, -6 dB, is not printed by the atlas: it is read off the atlas's curve, good to about 45 Hz (1x) and 90 Hz (2x).
 'half-band-248':    {44100:(21.477,21.908,22.04,23.035,6.0,166.0,0.0000, 0.00,1.1,2.0,2.4,247), 48000:(23.376,23.846,23.99,25.073,6.0,164.9,0.0,0.0,1.0,1.8,2.2,245),
           88200:(42.954,43.816,44.10,46.071,6.0,164.2,0.0,0.0,0.6,1.0,1.2,247), 96000:(46.753,47.691,48.00,50.145,6.0,164.2,0.0,0.0,0.5,0.9,1.1,250)},
 'half-band-34': {44100:(19.188,21.322,22.03,26.548,6.0,24.9,0.1000,-0.51,0.3,0.4,0.4,35), 48000:(20.885,23.208,23.98,28.896,6.0,59.8,0.0089,-0.01,0.2,0.3,0.3,34),
           88200:(38.367,42.642,44.09,53.105,6.0,108.9,0.0,0.0,0.1,0.2,0.2,35), 96000:(41.760,46.413,47.98,57.801,6.0,108.9,0.0,0.0,0.1,0.2,0.2,38)},
 'half-band-64':  {44100:(20.251,21.598,22.04,24.985,6.0,47.6,0.0363,-0.04,0.4,0.6,0.7,62), 48000:(22.042,23.508,23.99,27.195,6.0,133.8,0.0,0.0,0.4,0.6,0.6,62),
           88200:(40.499,43.195,44.09,49.975,6.0,133.9,0.0,0.0,0.2,0.3,0.3,62), 96000:(44.081,47.015,48.00,54.395,6.0,133.9,0.0,0.0,0.2,0.3,0.3,67)},
 'half-band-128':  {44100:(21.065,21.804,22.05,23.700,6.0,158.2,0.0,0.0,0.7,1.1,1.4,128), 48000:(22.928,23.732,24.00,25.796,6.0,156.7,0.0,0.0,0.7,1.1,1.3,125),
           88200:(42.129,43.608,44.12,47.401,6.0,158.9,0.0,0.0,0.4,0.6,0.7,123), 96000:(45.855,47.465,48.02,51.593,6.0,158.1,0.0,0.0,0.3,0.5,0.6,125)},
 'half-band-256':  {44100:(21.478,21.909,22.04,23.039,6.0,166.4,0.0,0.0,1.1,2.0,2.5,247), 48000:(23.377,23.846,23.99,25.076,6.0,165.8,0.0,0.0,1.1,1.8,2.3,250),
           88200:(42.955,43.817,44.10,46.078,6.0,163.8,0.0,0.0,0.6,1.0,1.2,247), 96000:(46.754,47.692,48.00,50.153,6.0,163.8,0.0,0.0,0.5,0.9,1.1,250)},
 'crossfade-2': {44100:(3.109,15.886,22.08,344.715,6.0,7.3,0.1115,-4.87,0,0,0,0), 48000:(3.357,17.286,24.03,375.199,6.0,8.4,0.1097,-4.07,0,0,0,0),
           88200:(5.973,31.728,44.15,349.211,6.0,16.7,0.1029,-1.16,0,0,0,0), 96000:(6.487,34.532,48.06,380.094,6.0,17.8,0.1024,-0.98,0,0,0,0)},
 'cubic-4': {44100:(7.023,17.820,21.88,341.721,6.1,8.3,0.1000,-4.44,0,0,0,4), 48000:(7.644,19.396,23.81,371.941,6.1,10.2,0.1,-3.33,0,0,0,5),
           88200:(14.045,35.641,43.75,342.945,6.1,26.9,0.1,-0.38,0,0,0,0), 96000:(15.287,38.793,47.62,373.274,6.1,29.4,0.1,-0.28,0,0,0,0)},
 'least-ringing-44': {44100:(20.443,21.237,21.60,67.133,13.0,47.0,0.1421,0.10,0.5,0.5,0.5,49), 48000:(22.251,23.115,23.51,73.070,13.0,56.3,0.0350,0.02,0.4,0.5,0.5,48),
           88200:(40.887,42.474,43.16,134.221,13.0,75.5,0.0028,0.0,0.2,0.3,0.3,44), 96000:(44.503,46.231,46.98,146.091,13.0,76.8,0.0023,0.0,0.2,0.2,0.2,48)},
}
