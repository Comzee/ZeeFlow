# SPDX-License-Identifier: MIT
"""The running code against follow.py, the plain version of the same thing.   python3 check.py SHAPE   (the built example `shape`; half a minute)"""
import subprocess
import sys
import tempfile

import numpy as np

import follow
import signals

if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as d:
        for fs in (44100, 48000, 88200, 96000, 176400, 192000):
            tables, worst = follow.Tables(fs), []
            for kind in ('dance, clipped', 'piano', 'speech', 'fade to nothing'):
                x = np.clip(signals.make(kind, 7, fs, 2)[0], -1, 1)
                x.tofile(d + '/x')
                subprocess.run([sys.argv[1], d + '/x', d + '/h', '--rate', str(fs), '--taps'], check=True)
                h = np.fromfile(d + '/h').reshape(-1, follow.ORDER)
                rows = follow.coefficients(x, fs, tables)[1][:len(h), 1:]
                worst.append(np.abs(h - rows).max())
            print('%6d Hz: taps differ by %.1e at most; noise in all at rest %.3f dB' % (fs, max(worst), follow.db(np.sum(tables.rest ** 2))))
