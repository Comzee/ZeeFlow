# SPDX-License-Identifier: MIT
"""The poles of the deep shapes in src/lib.rs: a Butterworth high-pass whose highest gain is given. Prints the frequency of all its poles.
Usage: deep_shapes.py"""
# SOURCE: common | Butterworth poles, bilinear transform with prewarping
# SOURCE: own | the peak gains were found by trying which ones stay stable at 0 dBFS: docs/dsp/dsd-words-notes.md "The deep shapes"
import numpy as np
from scipy.optimize import brentq

def peak(hz, order, word_rate):
    """Gain of the noise transfer function at half the word rate, with all zeros at 0 Hz: its highest."""
    side = np.arange(order)-(order-1)/2
    s = np.tan(np.pi*hz/word_rate)*np.exp(1j*np.pi*side/order)
    p = (1-s)/(1+s)
    return abs(np.prod(2/(1+p)))

for name, order, bits, multiple, gain in [
        ("DOUBLE_7_DEEP", 7, 2, 512, 1.48), ("SWING_5_DEEP", 5, 4, 1024, 1.44), ("SWING_7_DEEP", 7, 4, 1024, 1.38),
        ("EDGE_5", 5, 8, 1024, 1.8), ("EDGE_7", 7, 8, 1024, 1.65)]:
    rate = multiple*44100/bits
    print(f"{name:14s} {brentq(lambda hz: peak(hz, order, rate)-gain, 1e3, .4*rate)/1e3:.1f} kHz")
