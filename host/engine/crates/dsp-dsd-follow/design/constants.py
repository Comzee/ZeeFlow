# SPDX-License-Identifier: MIT
"""Print the constants of src/shapes.rs from the finished fits in fits/ (made by fit.py; see run_fits.sh)."""
import json,os
H=os.path.dirname(os.path.abspath(__file__))+'/fits/'
D=[('FIVE','five',.08),('FIVE_DEEP','five_deep',.08),('SEVEN','seven',.04),('SEVEN_DEEP','seven_deep',.04),('SEVEN_WIDE','seven_wide',.04)]
f=lambda v:f'{v:.6f}'.rstrip('0')
for const,name,d in D:
    steps=[('quiet',0.)] if name in ('five','seven') else []
    steps+=[('full',.4),('loud',.8)]; out=[]; th=None
    for s,level in steps:
        o=json.load(open(H+f'{name}_{s}.json')); th=o['th'] if th is None else th
        assert max(abs(a-b) for a,b in zip(th,o['th']))<1e-12,(name,s)
        c=sorted([p for p in o['poles'] if p[1]>1e-9],key=lambda p:-p[1]); r=[p[0] for p in o['poles'] if abs(p[1])<=1e-9]; assert len(r)==1
        ps=[f'({f(a)}, {f(b)})' for a,b in c]+['NONE']*(3-len(c)); out.append(f'({level}, poles({f(r[0])}, {", ".join(ps)}))')
    print(f'const {const}: Shape = Shape {{\n    zeros: &[{", ".join(f(t) for t in th)}],\n    dither: {d},\n    steps: &[\n        '+',\n        '.join(out)+',\n    ],\n};')
