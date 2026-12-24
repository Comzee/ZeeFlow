# SPDX-License-Identifier: MIT
"""The word loop once more, straight from the formulas in docs/dsp/dsd-words-notes.md, in 40-digit arithmetic. Its bits are the reference for the crate's test.
Usage: reference.py            all presets, two at a time; writes ../tests/reference.txt
The only thing shared with the crate is the catalogue in src/lib.rs, which is read from there."""
# SOURCE: own | docs/dsp/dsd-words-notes.md, "Running Fourier sums" to "Overload"
import math
import re
from pathlib import Path
from multiprocessing import Pool
from mpmath import mp, mpf, mpc, expj, tan, pi, ceil

mp.dps = 40
CRATE = Path(__file__).resolve().parent.parent
CATALOG = (CRATE/"src/lib.rs").read_text()
BITS = 12000

FIFTH, SEVENTH = math.pi/5, math.pi/7

def table(text):
    """A list written in Rust, as Python understands it."""
    return eval(text.replace("&", ""), {"FIFTH": FIFTH, "SEVENTH": SEVENTH})

def spec(name):
    kind, args = re.search(r'\n    (deep_double|double|long)\("%s", (.*)\),' % name, CATALOG).groups()
    # SOURCE: own | src/lib.rs, deep_double uses the same writer with DOUBLE_7_DEEP
    if kind == "deep_double":
        kind, args = "double", args + ", DOUBLE_7_DEEP"
    *writing, dither, shape = args.split(", ")
    writing = {"double": lambda: "Steady" if writing[0] == "true" else "Double", "long": lambda: writing[0].split("::")[1]}[kind]()
    quiet, bends = re.search(r"const %s: Shape = shape\((&\[.*?\]), (&\[.*\])\);" % shape, CATALOG).groups()
    ladder = dict(re.findall(r"(\w+): ([\d.]+)", re.search(r"const LADDER: Ladder = Ladder \{(.*?)\}", CATALOG).group(1)))
    if kind == "double": ladder.update(re.findall(r"(\w+): ([\d.]+)", re.search(r"const DOUBLE_LADDER: Ladder = Ladder \{(.*?)\}", CATALOG).group(1)))
    return writing, float(dither), {"double": 512, "long": 1024}[kind]*44100, table(quiet), table(bends), {k: float(v) for k, v in ladder.items()}

def signal(n):
    """A triangle, first to 0 dBFS, then almost to the ceiling; here at half the size of the crate's input. Every value is exact in binary."""
    p = n % 4096
    return (1-mpf(abs(p-2048))/1024)*(mpf(1)/2 if n < BITS//2 else mpf(45)/64)

class Random:    # SplitMix64
    def __init__(self, seed): self.s = seed
    def uniform(self):
        M = (1 << 64)-1; self.s = (self.s+0x9e3779b97f4a7c15) & M; z = self.s
        z = ((z ^ (z >> 30))*0xbf58476d1ce4e5b9) & M; z = ((z ^ (z >> 27))*0x94d049bb133111eb) & M; z ^= z >> 31
        # The crate turns the signed 64-bit number into a double first.
        return mpf(float(z-(1 << 64) if z >> 63 else z))/mpf(2)**64

def nearest(want, bits, least, most): return int(min(max((want+1)*bits/2, least), most)+0.5)

class Writer:
    """Level to string of bits, with the rules of the notes, "The writers"."""
    def __init__(self, kind):
        self.kind = kind; self.last = 0; self.surplus = 0; self.rising = False; self.k = 2; self.later = False
        self.bits = {"Double": 2, "Steady": 2, "Swing": 4, "Pulse": 8, "Edge": 8}[kind]
    def __call__(self, want, free):
        if self.bits == 2:
            k = nearest(want, 2, 0, 2)
            if k == 1:
                few = "10" if self.last else "01"; many = "01" if self.last else "10"
                word = many if self.kind == "Steady" and self.surplus < 0 else few
            else: word = "11" if k else "00"
            line = str(self.last)+word; edges = line.count("01")+line.count("10")
            self.surplus = min(max(self.surplus+edges-1, -32), 32); self.last = int(word[1]); return word
        if self.bits == 4:
            k = nearest(want, 4, 0 if free or self.k else 1, 4 if free or self.k < 4 else 3)
            self.k = k; self.rising = not self.rising
            return "0"*(4-k)+"1"*k if self.rising else "1"*k+"0"*(4-k)
        k = nearest(want, 8, 0 if free else 1, 8 if free else 7); z = 8-k
        if self.kind == "Edge":
            self.rising = not self.rising
            return "0"*z+"1"*k if self.rising else "1"*k+"0"*z
        if z < 2: behind = z
        elif z % 2: self.later = not self.later; behind = z//2+(1 if self.later else 0)
        else: behind = z//2
        return "0"*(z-behind)+"1"*k+"0"*behind

def run(name):
    kind, dither, rate, quiet, bends, ladder = spec(name)
    write = Writer(kind); N = write.bits; fw = mpf(rate)/N
    turn1 = [expj(2*pi*mpf(q)/rate) for q in [0.]+quiet]            # per bit
    turn = [t**N for t in turn1]
    zeros = [turn[0]]+[z for t in turn[1:] for z in (t, t.conjugate())]
    weight = [[t**(N-1-n)/N for n in range(N)] for t in turn1]
    flat = [sum(w) for w in weight]
    rungs = []
    for r in range(int(ladder["rungs"])):
        poles = []
        for hz, angle in bends:
            w = tan(pi*min(mpf(hz)*mpf(ladder["ratio"])**r/fw, mpf(.45)))
            for side in ((0,) if angle == 0 else (1, -1)): s = w*expj(side*mpf(angle)); poles.append((1-s)/(1+s))
        gains = []
        for i, t in enumerate(turn):
            k = mpc(1)
            for p in poles: k *= t-p
            for j, z in enumerate(zeros):
                if j != (0 if i == 0 else 2*i-1): k /= t-z
            gains.append(k/(t*flat[i])*(1 if i == 0 else 2))
        rungs.append((gains, 1-sum((g*f).real for g, f in zip(gains, flat))))
    stay = int(ceil(mpf(ladder["stay"])*fw/min(b[0] for b in bends))); trip = 1+mpf(1)/N+mpf(ladder["margin"]); step = mpf(2)/N
    resting, previous = mpf(1), mpf(0)
    x = [mpc(0)]*len(turn); rng = Random(1); rung = 0; left = 0; out = ""
    for at in range(0, BITS, N):
        u = [signal(at+n) for n in range(N)]; mean = sum(u)/N
        x = [a*t+sum(v*w for v, w in zip(u, ws)) for a, t, ws in zip(x, turn, weight)]
        level = lambda r: sum((g*a).real for g, a in zip(rungs[r][0], x))+rungs[r][1]*mean
        want = level(rung)
        if rung:
            left -= 1
            if left == 0: rung -= 1; left = stay
        if abs(want) > trip:
            while rung+1 < len(rungs):
                rung += 1; left = stay; want = level(rung)
                if abs(want) <= trip: break
            assert abs(want) <= 5
        # SOURCE: own | docs/dsp/dsd-words-notes.md "Quiet two-bit words", detector at byte boundaries
        width = mpf(dither)
        if name in ("seven-double", "seven-steady"):
            if at % 8 == 0:
                peak = max(abs(signal(at+n)) for n in range(8))
                slow = abs(signal(at+7)-previous) < mpf(1)/2**24
                previous = signal(at+7)
                resting = min(1, resting + mpf(1)/2048) if slow and peak < mpf(1)/256 else 0
            width += (1-width)*resting
        word = write(want+width*step*rng.uniform(), rung >= ladder["free"])
        x = [a-sum((1 if b == "1" else -1)*w for b, w in zip(word, ws)) for a, ws in zip(x, weight)]
        out += word
    return f"{name} {int(out, 2):0{BITS//4}x}"

if __name__ == "__main__":
    names = re.findall(r'\n    (?:deep_double|double|long)\("([\w-]+)"', CATALOG)
    with Pool(2) as pool: lines = pool.map(run, names, chunksize=1)
    (CRATE/"tests/reference.txt").write_text("\n".join(lines)+"\n")
    for line in lines: print(line[:60], "...")
