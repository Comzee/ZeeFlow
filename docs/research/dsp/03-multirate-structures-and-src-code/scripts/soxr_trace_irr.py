#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""soxr_trace_irr.py LIB: libsoxr stage plans for irrational/near-unity ratios (coefficient interpolation in action).
SOXR_TRACE=1 python3 -I soxr_trace_irr.py build/soxr-trace/libsoxr-trace.so 2> soxr_trace_irr.out"""
import sys, importlib.util
spec = importlib.util.spec_from_file_location("t", __file__.replace("soxr_trace_irr.py", "soxr_trace.py")); t = importlib.util.module_from_spec(spec)
sys.argv = [sys.argv[0], sys.argv[1]]; spec.loader.exec_module(t)
for fin, fout in [(44100, 48001), (44100, 44100 * 1.0001), (48000, 705600), (44100, 768000 * 1.00001)]:
    for name, r in [("HQ", 4), ("VHQ", 6), ("32b", 7)]:
        t.run(fin, fout, r, label=name)
