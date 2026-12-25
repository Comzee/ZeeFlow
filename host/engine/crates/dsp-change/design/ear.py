# SPDX-License-Identifier: MIT
"""The ruler: how loud is what a change of level adds, against the threshold of hearing. Shared by the scripts here.

Threshold in quiet: ISO 389-7:2005 Table 1, free field, as in dsp-level/design/ramp_study.py. Auditory filters: ERB of Glasberg and Moore
1990. The ear adds up energy near threshold for about 200 ms.
"""
import numpy as np

F = np.array([20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500, 14000, 16000, 18000.])
T = np.array([78.5, 68.7, 59.5, 51.1, 44.0, 37.5, 31.5, 26.5, 22.1, 17.9, 14.4, 11.4, 8.6, 6.2, 4.4, 3.0, 2.2, 2.4, 3.5, 1.7, -1.3, -4.2, -6.0, -5.4, -1.5, 6.0, 12.6, 13.9, 12.3, 18.4, 40.2, 73.2])
SPL = 100.0          # a sine at full scale
INTEGRATION = 0.2    # s

def threshold(f): return np.interp(np.log(np.maximum(f, 1e-3)), np.log(F), T)
def erb(f): return 24.7 * (4.37 * f / 1000 + 1)
def erb_number(f): return 21.4 * np.log10(1 + 0.00437 * f)
def from_erb_number(e): return (10 ** (e / 21.4) - 1) / 0.00437

def apart(f, f0):
    """What the tone itself excites is not counted: bands less than an ERB of the tone and half an own one away."""
    return np.abs(f - f0) > erb(f0) + erb(f) / 2

def allowed_density(f):
    """Energy a hertz (one-sided, in units of full scale squared x s) that puts one ERB just at the threshold."""
    return 0.5 * 10 ** ((threshold(f) - SPL) / 10) * INTEGRATION / erb(f)
