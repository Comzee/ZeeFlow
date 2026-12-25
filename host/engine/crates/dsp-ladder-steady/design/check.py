# SPDX-License-Identifier: MIT
"""Slow 60-digit reference of the stream, including clipping.   python3 check.py > ../tests/words.txt
Reuse the independent SplitMix/xoshiro
integer arithmetic of dsp-dither/design/generator.py (MIT, same workspace)."""
import sys
from decimal import Decimal as D, getcontext, ROUND_FLOOR
import numpy as np
from shape import design, HERE, RATES

sys.path.insert(0,str(HERE/'../../dsp-dither/design'))
import generator

getcontext().prec = 60


def direct(x, rate, bits, gap, seed, channel):
    # Direct convolution instead of the transposed FIR, and draw a point between
    # *physical* levels instead of inverting the curve. The tap values are the
    # binary64 numbers delivered by the design.
    h = [D(float(a)) for a in design(rate)[1:]]
    history = [D(0)]*len(h)
    scale = 2**(bits-1)
    g = D(gap)
    offset = (g-1)/2
    s = generator.stream(seed,channel)
    lost = 0
    for value in x:
        v = D(float(value))*scale + sum(a*b for a,b in zip(history,h))
        upper, lower = divmod(generator.draw(s),2**32)
        target = v + ((D(upper)+D('.5'))/2**32-D('.5'))/4
        u = (D(lower)+D('.5'))/2**32
        def level(q):
            return q + (offset if q>=0 else -offset)
        q = int(target.to_integral_value(rounding=ROUND_FLOOR))-1
        while level(q+1) <= target:
            q += 1
        if target >= u*level(q)+(1-u)*level(q+1):
            q += 1
        history = [level(q)-v]+history[:-1]
        if lost*value > 0 and abs(value) >= .99 and abs(q+lost-value*scale) <= 9.5:
            q += lost
        out = min(scale-1,max(-scale,q))
        if rate >= 176400:
            lost = max(-4,min(4,q-out))
        yield out


def check():
    for rate in RATES:
        for bits,gap,seed,channel in [(16,1.,3,0),(18,1.25,7,1),(20,.81,2**64-1,2)]:
            n = np.arange(1500)
            x = (((n*40503+12345) % 65536)-32768)/32768.
            x[n%3!=0] *= 2.**(2-bits)
            x[100:120],x[120:145],x[145:345] = 1,-1,0
            q = list(direct(x,rate,bits,gap,seed,channel))
            signature = 0
            for v in q:
                signature = (signature * 1099511628211 + (v & 0xffffffff)) % (2**64)
            print(rate, bits, gap, seed, channel, signature)


if __name__ == '__main__':
    check()
