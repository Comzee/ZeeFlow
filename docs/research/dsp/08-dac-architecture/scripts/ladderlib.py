# SPDX-License-Identifier: MIT
"""Shared helpers: ctypes wrapper for ladderlib.c, ladder models (offset binary, sign-magnitude, segmented) and
the in-band error measurement.  All levels are in 24-bit LSB; full scale is 2^23."""
import ctypes, os, subprocess, tempfile
import numpy as np
NB = 24; HALF = 1 << 23; FS = 705600.0; B = 20000.0
_here = os.path.dirname(os.path.abspath(__file__))
_so = os.path.join(tempfile.gettempdir(), "dsp08-ladderlib-%d.so" % os.getuid())
if not os.path.exists(_so) or os.path.getmtime(_so) < os.path.getmtime(os.path.join(_here, "ladderlib.c")):
    subprocess.check_call(["gcc", "-O2", "-shared", "-fPIC", "-o", _so, os.path.join(_here, "ladderlib.c"), "-lm"])
_l = ctypes.CDLL(_so); _p = np.ctypeslib.ndpointer(np.float64, flags="C")
_l.shape.argtypes = [_p, _p, ctypes.c_long, ctypes.c_int, ctypes.c_double, ctypes.c_void_p, ctypes.c_int, ctypes.c_int, _p]
_l.shape.restype = None

def shape(x, rng, bits=24, order=0, w=None, kind=0):
    """order 0 = TPDF only, k = (1-z^-1)^k.  w: known weights (absolute, LSB) for known-level feedback."""
    x = np.ascontiguousarray(x, float); n = len(x); y = np.empty(n)
    d = rng.random(n) - rng.random(n)
    p = None if w is None else np.ascontiguousarray(w, float).ctypes.data_as(ctypes.c_void_p)
    _l.shape(x, d, n, order, 2.0**(24 - bits), p, NB, kind, y)
    return y.astype(np.int64)

def ob(c, e):                      # offset binary, relative weight errors e[24]; returns the ERROR (LSB)
    u = c + HALF; r = np.zeros(len(c))
    for k in range(NB): r += ((u >> k) & 1) * (2.0**k * e[k])
    return r
def sm(c, ep, en):                 # sign-magnitude, two independent 23-bit ladders
    m = np.abs(c); rp = np.zeros(len(c)); rn = np.zeros(len(c))
    for k in range(NB - 1):
        b = (m >> k) & 1; rp += b * (2.0**k * ep[k]); rn += b * (2.0**k * en[k])
    return np.where(c >= 0, rp, -rn)
def seg(c, et, eb, M=6):           # top M bits thermometer (2^M-1 equal elements), the rest binary
    u = c + HALF; t = u >> (NB - M); cum = np.concatenate([[0.0], np.cumsum(et)]) * 2.0**(NB - M)
    r = cum[t]
    for k in range(NB - M): r = r + ((u >> k) & 1) * (2.0**k * eb[k])
    return r

def inband(y, f0, fs=FS, amp=None, hi=B):
    """in-band error (dB re full-scale sine) after removing the tone, and the tone's level error (dB re amp)"""
    n = len(y); t = np.arange(n) / fs
    M = np.stack([np.sin(2*np.pi*f0*t), np.cos(2*np.pi*f0*t), np.ones(n)], 1)
    c = np.linalg.lstsq(M, y, rcond=None)[0]; r = y - M @ c
    w = np.blackman(n); P = np.abs(np.fft.rfft(r * w))**2 / np.sum(w**2) * 2 / n
    f = np.fft.rfftfreq(n, 1 / fs)
    e = 10*np.log10(P[(f > 20) & (f < hi)].sum() / (0.5 * HALF**2) + 1e-30)
    return (e, None) if amp is None else (e, 20*np.log10(np.hypot(c[0], c[1]) / amp))
