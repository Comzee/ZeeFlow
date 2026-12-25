# SPDX-License-Identifier: MIT
"""The finished tool against the careful person, at places neither was told about. It gets WAV files and gives back a tone setup;
only that text is judged. PROGRAM is the built zeeflow-host. Usage: try_tool.py PROGRAM KIND SEED... [measured=6] [low=told] [bound=no] [each=yes] [settings of the tool]"""
import re, struct, subprocess, sys, tempfile, pathlib, time
import numpy as np
from rooms import F, cached
from judge import judge, table, KEYS
from methods import chain, person, curve

def write_wav(path, x, rate):
    x = np.asarray(x, "<f8"); head = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36+8*len(x), b"WAVE", b"fmt ", 16, 3, 1, rate, rate*8, 8, 64, b"data", 8*len(x))
    pathlib.Path(path).write_bytes(head+x.tobytes())
def responses(H, rate=4000):
    """Impulse responses, four seconds, from spectra on the grid; 20 ms of silence ahead."""
    n = 4*rate; X = np.zeros(H.shape[:-1]+(n//2+1,), complex); X[..., :len(F)] = H*np.exp(-2j*np.pi*F*0.02)
    return np.fft.irfft(X, n)*rate/1000
def read_tone(text):
    G = []
    for line in text.splitlines():
        if line.startswith("pipe"): G.append(chain([tuple(map(float, b)) for b in re.findall(r"peak f=(\S+) q=(\S+) g=(\S+)", line)]))
    return np.array(G)
def tool(program, sc, *settings, keep=None):
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(keep or d); d.mkdir(exist_ok=True)
        for s, name in enumerate(("left", "right")):
            for p, h in enumerate(responses(sc["H"][s])): write_wav(d/f"{name}-{p+1}.wav", h, 4000)
        r = subprocess.run([program, "--room", str(d), *settings], capture_output=True, text=True)
        if r.returncode: raise SystemExit(r.stderr)
        return read_tone((d/"room.tone").read_text()), r.stdout
def said(report):
    """What the report promises: one loudspeaker and its worst place, both and their worst place."""
    n = re.findall(r"^  +(?:one loudspeaker|at the worst place|same music in both) +(\S+) +(\S+)$", report, re.M); return [float(b) for _, b in n]
if __name__ == "__main__":
    program, kind = sys.argv[1:3]; seeds = [int(a) for a in sys.argv[3:] if "=" not in a]; rest = [a for a in sys.argv[3:] if "=" in a]
    more = {k: int(v) for k, v in (a.split("=") for a in rest if a.startswith("measured"))}; told = "low=told" in rest
    settings = [a for a in rest if not a.startswith("measured") and a not in ("low=told", "bound=no", "each=yes")]
    all_, promised, spent, single = {}, [], 0, []
    for seed in seeds:
        sc = cached(seed, kind, **more); r, worst = judge(sc, np.ones((2, len(F)))); low = [f"low={sc['f0']:.1f}"] if told else []
        t = time.time(); G, report = tool(program, sc, *low, *settings); spent += time.time()-t
        rows = {"nothing": r, **({} if "bound=no" in rest else {"bound, apart, +3 dB": judge(sc, curve(sc, 1/24, up=3, down=40, source="U", tied=True), worst=worst)[0]}), "person: 6 cuts": judge(sc, person(sc)[0], worst=worst)[0], "person, level of the mids": judge(sc, person(sc, tied=True)[0], worst=worst)[0], "this tool": judge(sc, G, worst=worst)[0]}
        for k, v in rows.items(): all_.setdefault(k, []).append(v)
        promised.append(said(report)+[rows["this tool"]["d3"], rows["this tool"]["d3 both"]])
    table({k: {q: np.mean([r[q] for r in v]) for q in v[0]} for k, v in all_.items()}, KEYS)
    a, b = all_["person: 6 cuts"], all_["this tool"]
    for who in ("person: 6 cuts", "person, level of the mids"):
        print("of %d rooms the tool is better than \"%s\" in:" % (len(a), who), {k: int(sum(y[k] < x[k] for x, y in zip(all_[who], b))) for k in ("own d3", "own both", "d3", "d3 worst", "d3 both", "d3 both worst", "ring", "ring both", "T30")})
    print("worse than nothing:", {k: int(sum(y[k] > x[k]+.05 for x, y in zip(all_["nothing"], b))) for k in ("d3", "d3 worst", "d3 both", "ring", "T30")}, "%.1f s each" % (spent/len(seeds)))
    if "each=yes" in rest:
        for i, seed in enumerate(seeds): print("room %3d, nothing / person / tool:" % seed, *("%s %.2f %.2f %.2f" % (k, all_["nothing"][i][k], a[i][k], b[i][k]) for k in ("d3", "d3 worst", "d3 both", "ring")), sep="  ")
    p = np.array(promised); print("the report's promise against the truth: one %.1f / %.1f dB, both %.1f / %.1f dB" % (p[:, 0].mean(), p[:, -2].mean(), p[:, 2].mean(), p[:, -1].mean()))
