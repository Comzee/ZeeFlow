# SPDX-License-Identifier: MIT
"""How bold may the loops for loud music be? For each row of factors: noise from 20 Hz to 20 kHz under loud tones, then overloads under hard signals.

python3 row.py NAME samples_log2 seeds edge_us row ...     a row is 1,.93,.84,.7,.55,.5 for a modulation of 0.3 to 0.8; BENCH as for fit.py
Overloads: steady level, 997 Hz, 20 kHz, square wave and random jumps together, at the modulations LEVEL.
These signals miss the rare slips on music and tones below full scale: count those with examples/slips.rs."""
import sys,json,os
from ql import *; from masks import RATE
LEVEL=(0,.1,.28,.36,.4,.44,.48,.52,.58,.65,.7)
if __name__=='__main__':
    name,n,seeds,edge=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),float(sys.argv[4]); b=Bench()
    s=json.load(open(os.path.dirname(os.path.abspath(__file__))+f"/fits/{name}.json")); p=[complex(*v) for v in s['poles']]; loop=(RATE,s['dither'],s['th'],p)
    for row in sys.argv[5:]:
        calm=[float(v) for v in row.split(',')]; noise=lambda *x:'%.1f%s'%(lambda r:(r[0],'*' if r[1] else ''))(b.ask('noise',*loop,calm,0,*x,21,19,5))
        print(name,row,'| -3 -1 0 +1.5 +2.9 dBFS:',*(noise(.5*10**(db/20),997,0,0) for db in (-3,-1,0,1.5,2.9)),'| 19+20 kHz:',noise(.25,18997,.25,19997),
              '| overloads',[int(sum(b.ask('hold',*loop,calm,v,n,k,edge).sum() for k in range(1,seeds+1))) for v in LEVEL],flush=True)
