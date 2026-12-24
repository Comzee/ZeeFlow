#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""measure_soxr_vr.py: libsoxr's variable-rate engine (vr32, selected by SOXR_VR as PulseAudio's soxr-* methods do)
against the constant-rate VHQ engine, by impulse at x2 and x16. Uses measure_src.py's helpers."""
import importlib.util, sys
spec = importlib.util.spec_from_file_location("m", __file__.replace("measure_soxr_vr.py", "measure_src.py"))
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
for fi, fo, nin, pos in [(44100., 88200., 16384, 8192), (44100., 705600., 8192, 4096), (44100., 48000., 16384, 8192)]:
    x = m.impulse(nin, pos)
    for nm, rec, fl in [("soxr VHQ (cr64)", 6, 0), ("soxr VHQ|SOXR_VR (vr32)", 6, 32), ("soxr MQ|SOXR_VR (vr32)", 2, 32)]:
        y = m.run_soxr(x, fi, fo, rec, fl)
        eng = "?"
        if fo / fi == int(fo / fi): print(m.analyse(y, int(fo / fi), fo, f"{fi:g}->{fo:g} {nm}"))
        else: print(f"{fi:g}->{fo:g} {nm}: {len(y)} samples out (non-integer ratio: impulse not LTI, not analysed)")
