# SPDX-License-Identifier: MIT
"""Print the constants of src/shapes.rs from the finished fits in fits/ (made by fit.py; see run_fits.sh)."""
import json,os
H=os.path.dirname(os.path.abspath(__file__))+'/fits/'
f=lambda v:f'{v:.6f}'.rstrip('0') if v else '0.0'
for const,name in [('FIVE','five-follow'),('FIVE_DEEP','five-follow-deep'),('SEVEN','seven-follow'),('SEVEN_DEEP','seven-follow-deep'),('SEVEN_WIDE','seven-follow-wide')]:
    o=json.load(open(H+name+'.json')); c=sorted([p for p in o['poles'] if p[1]>1e-9],key=lambda p:-p[1]); r=[p[0] for p in o['poles'] if abs(p[1])<=1e-9]; assert len(r)==1
    pairs=', '.join([f'({f(a)}, {f(b)})' for a,b in c]+['NONE']*(3-len(c)))
    print(f'const {const}: Shape = Shape {{ zeros: &[{", ".join(f(t) for t in o["th"])}], dither: {o["dither"]}, poles: Poles {{ real: {f(r[0])}, pairs: [{pairs}] }}, calm: CALM_{"WIDE" if const=="SEVEN_WIDE" else len(o["poles"])} }};')
