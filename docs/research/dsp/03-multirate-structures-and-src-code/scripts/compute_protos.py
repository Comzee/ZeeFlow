#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""compute_protos.py: prototype responses of resamplers that were not run, rebuilt from the formulas in their source code
(computed here, not measured): resampy kaiser_best/kaiser_fast (its own .npz tables), PipeWire's native resampler
(default exp window quality 4, and Kaiser quality 14), rubato/CamillaDSP AsyncSinc profiles, WebRTC SincResampler.
Each prototype is sampled as an x16 interpolator from 44.1k (so it is directly comparable to measure_src.py's x16 rows).
The coefficient interpolation the libraries use for non-integer ratios is not modelled here (for x16 most use exact phases).
Run: python3 compute_protos.py > compute_protos.out
"""
import sys, numpy as np
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from measure_src import analyse

L, FI = 16, 44100.0
FO = FI * L
RESAMPY = "build/code/resampy/resampy/data"   # a checkout of resampy

def resampy_proto(name):
    d = np.load(f"{RESAMPY}/{name}.npz")
    half, num_table, rolloff = d["half_window"], int(d["precision"]), float(d["rolloff"])   # the .npz "precision" holds 2**precision
    step = num_table // L                      # table points per output sample at x16
    right = half[::step]                               # samples at t = 0, 1/16, 2/16, ... input periods
    h = np.concatenate([right[:0:-1], right])          # symmetric
    return h * 1.0, f"resampy {name} (beta etc. in filters.py; table {num_table}/zero, roll {rolloff:.4f})"

def pipewire_proto(window, n_taps, cutoff, A=16.97789, kaiser_alpha=None):
    # resample-native.c: scale=min(cutoff*out/in, cutoff); n_taps=roundup8(ceil(n_taps/scale)); when upsampling with the
    # default cutoff, scale is raised to min(n_taps/(n_taps+K), .99), K=3 kaiser, 4 otherwise. Taps stored as float.
    scale = cutoff
    n = int(np.ceil(n_taps / scale)); n = (n + 7) // 8 * 8
    K = 3.0 if window == "kaiser" else 4.0
    scale = max(scale, min(n / (n + K), 0.99))
    tau = np.arange(-n * L // 2 + 1, n * L // 2) / L       # distance from centre, input periods
    x = 2 * tau / n
    if window == "exp":
        w = (np.exp(A * np.sqrt(np.maximum(0, 1 - x * x))) - 1) / (np.exp(A) - 1)
    else:
        beta = kaiser_alpha * np.pi
        w = np.i0(beta * np.sqrt(np.maximum(0, 1 - x * x))) / np.i0(beta)
    with np.errstate(invalid="ignore", divide="ignore"):
        s = np.where(np.abs(tau) < 1e-6, scale, np.sin(np.pi * tau * scale) / (np.pi * tau))
    return (s * w).astype(np.float32).astype(np.float64), f"PipeWire {window} {n_taps}->{n} taps cutoff {scale:.4f}"

def rubato_proto(sinc_len, window, factor):
    k = {"BlackmanHarris2": (13.745202940783823, 121.73532586374934, 5964.163279612051),
         "Blackman2": (9.506235102129398, 79.13120634953742, 1502.2316160588925),
         "Hann2": (5.38751148378734, 29.69451915489501, 184.82117462266237)}[window]
    n = float(sinc_len); cutoff = 1.0 / (k[0] / n + k[1] / n**2 + k[2] / n**3 + 1)
    tot = sinc_len * factor; m = np.arange(tot)
    if window.startswith("BlackmanHarris"):
        a = [0.35875, 0.48829, 0.14128, 0.01168]
        w = a[0] - a[1] * np.cos(2*np.pi*m/tot) + a[2] * np.cos(4*np.pi*m/tot) - a[3] * np.cos(6*np.pi*m/tot)
    elif window.startswith("Blackman"):
        w = 0.42 - 0.5 * np.cos(2*np.pi*m/tot) + 0.08 * np.cos(4*np.pi*m/tot)
    else:
        w = 0.5 - 0.5 * np.cos(2*np.pi*m/tot)
    w = w * w
    y = w * np.sinc((m - tot // 2) * cutoff / factor)
    step = factor // L
    return y[::step].copy(), f"rubato {window} sinc_len {sinc_len} cutoff {cutoff:.4f} (table x{factor})"

def webrtc_proto():
    K, scale, alpha = 32, 0.9, 0.16
    tau = np.arange(-K * L // 2 + 1, K * L // 2) / L           # offset from centre in input periods
    x = (tau + K / 2) / K
    w = 0.5 * (1 - alpha) - 0.5 * np.cos(2*np.pi*x) + 0.5 * alpha * np.cos(4*np.pi*x)
    with np.errstate(invalid="ignore", divide="ignore"):
        s = np.where(tau == 0, scale, np.sin(np.pi * tau * scale) / (np.pi * tau))
    return (s * w).astype(np.float32).astype(np.float64), "WebRTC SincResampler 32 taps Blackman(0.16) cutoff 0.9"

if __name__ == "__main__":
    print(f"#### prototypes rebuilt from source formulas, as x16 interpolators 44.1k -> 705.6k")
    for h, nm in [resampy_proto("kaiser_best"), resampy_proto("kaiser_fast"),
                  pipewire_proto("exp", 48, 0.923), pipewire_proto("exp", 256, 0.985), pipewire_proto("kaiser", 1024, 0.993, kaiser_alpha=5.131875),
                  rubato_proto(256, "BlackmanHarris2", 256), rubato_proto(192, "BlackmanHarris2", 512),
                  rubato_proto(128, "Blackman2", 1024), rubato_proto(64, "Hann2", 1024), webrtc_proto()]:
        print(analyse(h, L, FO, nm[:34]), "|", nm); sys.stdout.flush()
