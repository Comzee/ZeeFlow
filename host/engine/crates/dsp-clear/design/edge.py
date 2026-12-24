# SPDX-License-Identifier: MIT
"""The weights of the filters:  python3 edge.py [clear | hires]      (a few seconds to half a minute; prints the lines of src/edge.rs)

The response is a sum of narrow falling steps, each one a windowed sinc, with weights that are all >= 0 and add up to 1, so it
only ever falls. The impulse response is linear in the weights, and so is every demand, which makes the best weights a linear
program with one answer: the smallest s such that

    |ringing(t)| <= s * envelope(t)     envelope: -100 dB from the first argument on, then falling by the second, down to -230 dB
    level(21,021.8 Hz) >= -0.1 dB       and level(21,020 Hz) >= -0.001 dB;  the last step has ended at 22,050 Hz

Those are the demands of `clear`, for a source of 44.1 kHz; `hires`, for `clear-hires`, is drawn for 88.2 kHz, see SHAPES.

|ringing| is the size of the oscillation, whatever its phase, approached by 12 directions in the plane. Needs numpy and scipy.
The solver may return other weights with the same s on another version of scipy; what counts is the table it prints."""
import sys
import numpy as np
from scipy.optimize import linprog

# window: half its length; where the first step begins and the last one ends, Hz; (Hz, least dB); ringing: starts at ms, falls by dB
# per ms; grid of the times: ms while it starts, and later
SHAPES = {
    'clear': (0.060, (20900.0, 22050.0), [(21021.8, -0.1), (21020.0, -0.001)], 2.8, 25, (.06, .13)),
    'hires': (32768 / 88200, (43990.0, 44100.0), [(44000.0, -0.1)], 30, 2.425, (.6, 1.3)),
}
HALF_S, (FROM, TO), PASS, START, SLOPE, GRID = SHAPES[sys.argv[1] if len(sys.argv) > 1 else 'clear']
BETA = 40.0                                       # the Kaiser shape
DIRECTIONS = 12

half_step = np.sqrt(BETA ** 2 + np.pi ** 2) / (2 * np.pi * HALF_S)         # half the width of one step
count = int((TO - FROM - 2 * half_step) * 2.2 * HALF_S) + 1
cuts = np.linspace(FROM + half_step, TO - half_step, count)
window = lambda t: np.i0(BETA * np.sqrt(np.clip(1 - (t / HALF_S) ** 2, 0, 1))) / np.i0(BETA)

# One step: the running integral of the window's spectrum.
t = HALF_S * np.arange(-3000, 3001) / 3000
at = half_step * np.arange(-300, 301) / 300
spectrum = np.array([(window(t) * np.cos(2 * np.pi * f * t)).sum() for f in at])
rise = np.concatenate([[0], np.cumsum((spectrum[1:] + spectrum[:-1]) / 2)])
level = lambda hz: 1 - np.interp(hz - cuts, at, rise / rise[-1])           # of each step, at hz

centre = sum(p[0] for p in PASS[:1] + [(TO, 0)]) / 2
ms = np.concatenate([np.arange(START, START + 25 * GRID[0], GRID[0]), np.arange(START + 25 * GRID[0], HALF_S * 985, GRID[1])])
s = ms / 1000
envelope = 10 ** (np.maximum(-100 - SLOPE * (ms - START), -230) / 20)
swing = np.exp(2j * np.pi * np.outer(s, cuts - centre)) * (window(s) / (np.pi * s) / (2 * centre) / envelope)[:, None]
rows = np.vstack([np.concatenate([(swing * np.exp(-2j * np.pi * (d + .5) / DIRECTIONS)).real, -np.ones((len(s), 1))], 1) for d in range(DIRECTIONS)])
rows /= np.maximum(np.abs(rows[:, :-1]).max(1), 1)[:, None]
limits = np.zeros(len(rows))
for hz, db in PASS:
    rows = np.vstack([rows, np.append(-level(hz), 0)]); limits = np.append(limits, -10 ** (db / 20))
found = linprog(np.append(np.zeros(count), 1), A_ub=rows, b_ub=limits, A_eq=np.append(np.ones(count), 0)[None], b_eq=[1], bounds=(0, None),
                method='highs-ds', options=dict(time_limit=100, primal_feasibility_tolerance=1e-10, dual_feasibility_tolerance=1e-10))
if found.x is None:
    sys.exit(found.message)
weights = np.maximum(found.x[:count], 0); weights /= weights.sum()

fine = np.arange(GRID[0] / 15, HALF_S * 980, min(GRID[0] / 15, .02)) / 1000
turn = np.exp(2j * np.pi * np.outer(fine, cuts - centre))
size = np.abs(turn @ weights) * window(fine) / (np.pi * fine) / (2 * (weights * cuts).sum())
print(f'against the envelope {20 * np.log10(found.fun):+.1f} dB; last above, ms:', ', '.join(f'-{d} dB {fine[np.nonzero(size > 10 ** (-d / 20))[0][-1]] * 1e3:.2f}' for d in (60, 100, 140, 200)))
print(f'{count} steps from {float(cuts[0])!r} to {float(cuts[-1])!r} Hz')
print(' '.join(f'({j}, {w!r}),' for j, w in enumerate(weights.tolist()) if w > 0))
