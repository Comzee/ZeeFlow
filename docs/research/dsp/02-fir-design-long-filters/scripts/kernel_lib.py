# SPDX-License-Identifier: MIT
"""Full-length Kaiser-windowed sinc shared by the topic 02 scripts."""
import numpy as np
FS_IN = 44100.0


def kaiser(R, beta, fc):
    N = R * 65536 - 17  # 1,048,559 at R = 16, odd (Type I)
    n = np.arange(N) - (N - 1) / 2
    return np.sinc(2 * fc / (FS_IN * R) * n) * np.kaiser(N, beta), N
