# SPDX-License-Identifier: MIT
"""Values for tests/stage.rs, `the_correction_is_that_of_the_studies`: the estimator of headphone_fit.py on made-up curves.
Usage: python3 headphone_golden.py   (a second)"""
import numpy as np
from ears import F
from headphone_fit import estimate
from headphone_study import cap

x = np.log2(F)
def m(k): return 5 * np.sin(k * x) + 3 * np.cos(.7 * x) - 8 * np.exp(-.5 * ((x - np.log2(8000)) / .1)**2)
AT = [25, 50, 100, 200, 500, 1000, 2000, 4000, 6000, 8000, 10000, 14000]
for name, files, rigs, boost in [("ONE", [m(2.)], 1, 4.), ("THREE", [m(2.), m(2.3), m(1.8)], 2, 12.)]:
    c = cap(-estimate(np.array(files), rigs=rigs), boost)
    print(f"const {name}: [f64; 12] = [" + ", ".join(f"{v:.3f}" for v in np.interp(np.log2(AT), x, c)) + "];")
