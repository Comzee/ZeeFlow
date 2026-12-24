# SPDX-License-Identifier: MIT
"""Study 12. The floor under the logarithm of the minimum-phase filter, from the published group delay.

A minimum phase depends on the whole spectrum, also on how deep the stop band is taken to be. The group delay of the published
filter is printed at 1, 10 and 20 kHz; differences between them do not depend on where one puts time zero.
Data: Sautium, HQPlayer atlas v1 (2026), CC BY 4.0, https://sautium.net/hqplayer/atlas/ (us against the peak; no 20 kHz figure
where the filter has closed before). Run: python3 -I 12_floor.py
"""
import numpy as np
from scipy.special import ndtr

PRINTED = {44100: {1: -20.5, 10: 34.5}, 48000: {1: -18.9, 10: 21.8}, 88200: {1: -10.4, 10: -4.8, 20: 17.3}, 96000: {1: -9.5, 10: -5.3, 20: 10.9}}
CUT, SPAN, ENDS = 27 / 32, 256, 7.843


def delay(source, floor_db, over=4, m=1 << 17):
    """Group delay in us and its frequencies in kHz; the phase from the folded cepstrum at `over` times the source rate."""
    sigma = (SPAN - 2 / (16 if source < 50000 else 8)) / (2 * ENDS)
    x = np.minimum(np.arange(m), m - np.arange(m)) * (2 * over / m)
    size = ndtr((CUT - x) * np.pi * sigma) - ndtr((-CUT - x) * np.pi * sigma)
    c = np.fft.ifft(np.log(size + 10 ** (floor_db / 20))).real
    c[1:m // 2] *= 2
    c[m // 2 + 1:] = 0
    # The group delay is the transform of n c[n].
    return np.fft.fft(c * np.arange(m)).real[:m // 2] / (over * source) * 1e6, x[:m // 2] * source / 2000


print("Group delay between 1 kHz and 10 or 20 kHz: ours less printed, us. The printed figures are rounded: up to 0.1 is a fit")
print("   floor " + "".join(f"{s / 1000:>8.1f}k {k:2} kHz" for s, row in PRINTED.items() for k in row if k > 1) + "    rms")
for floor in (-160, -200, -240, -280, -300, -310, -320, -326, -332, -340, -360):
    d = []
    for source, row in PRINTED.items():
        g, f = delay(source, floor)
        at = lambda k: np.interp(k, f, g)
        d += [at(k) - at(1) - (row[k] - row[1]) for k in row if k > 1]
    print(f"{floor:5} dB " + "".join(f"{v:16.2f}" for v in d) + f"  {np.sqrt(np.mean(np.square(d))):7.3f}")
