#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How robust are the alias separators of alias_separation.py?  Script for model-based-reconstruction.md section 3b.

Differences from alias_separation.py: (1) the ADC is a real FIR decimator run on the 88.2 kHz waveform, so a partial that moves
along the transition band also changes level (there, each partial kept a constant ADC gain, which is only true without vibrato);
(2) the tracker gets no nominal f0: its references are all strong lines below 5 kHz, and the best-correlated one counts; (3) noise, weak treble partials, vibrato with
inharmonicity, two notes at once, a glide, and a separator that assumes a wrong ADC edge (this last case is vacuous here: the only true
partial in the band sits where A = 1 under both assumptions).
Target: the partials below 22.05 kHz at full amplitude (as before).  Error band 20-22.05 kHz, middle of the record.
'track' = FM-sign tracker, constant amplitude per 93 ms frame (the published version); 'track+AM' = same with a quadratic
amplitude law per frame.  Run: python3 alias_robustness.py   (about a minute)
"""
import numpy as np
from scipy import signal
import alias_separation as S

fs, N, t = S.fs, S.N, S.t
t2 = np.arange(2 * N) / (2 * fs)
trim = slice(int(0.25 * fs), N - int(0.25 * fs))
taper = signal.windows.tukey(N, 0.2)                        # the record's hard ends leak loud low partials into 20-22 kHz


def err_db(y, tg):
    w = np.hanning(trim.stop - trim.start)
    e = S.bandpass(np.pad((y - tg)[trim] * w, (0, N - len(w))), 20000, 22050)
    s = S.bandpass(np.pad(tg[trim] * w, (0, N - len(w))), 20000, 22050)
    return 10 * np.log10(np.sum(e ** 2) / np.sum(s ** 2))


def note(f0, B, vib, rate, slope, top, glide=0.0, seed=0, nmax=40):
    """returns (file part before noise, target part) for one note"""
    rg = np.random.default_rng(seed)
    n = np.arange(1, nmax + 1)
    fk = n * f0 * np.sqrt(1 + B * n ** 2)
    m = 1 + vib * np.sin(2 * np.pi * rate * t2) + glide * (t2 / t2[-1] - 0.5)
    cyc = np.cumsum(m) / (2 * fs)
    hi = np.zeros(2 * N); tg = np.zeros(2 * N)
    for k in range(nmax):
        if fk[k] * m.max() > 2 * 22050 - 100: break
        a = 0.3 * 10 ** (-slope * np.log2(k + 1) / 20) * 10 ** ((top if fk[k] > 19000 else 0) / 20)
        c = a * np.cos(2 * np.pi * fk[k] * cyc + rg.uniform(0, 2 * np.pi))
        hi += c
        if fk[k] < 22050: tg += c
    lo = np.convolve(hi, S.H_HB, mode="same")[::2]
    return lo, tg[::2]


def track(x, order, gate=-0.5, Aassumed=S.A):
    f, P = signal.welch(x, fs=fs, nperseg=8192)
    lowm = (f > 200) & (f < 5000)
    dbL = 10 * np.log10(P + 1e-300); dbL[~lowm] = -400
    lp, _ = signal.find_peaks(dbL, height=dbL.max() - 30, distance=30)
    refs = [S.analytic_if(x, f[q], 0.15 * f[q])[0] for q in lp]
    dbP = 10 * np.log10(P + 1e-300)
    m = (f > 19500) & (f < 22000)
    pk, _ = signal.find_peaks(dbP[m], prominence=12, distance=int(250 / (f[1] - f[0])))
    sl = trim
    out = x.copy(); ver = []
    for fc in f[m][pk]:
        tr, env = S.analytic_if(x, fc, 500)
        rs = [np.corrcoef(tr[sl], ref[sl])[0, 1] if np.std(ref[sl]) > 0.05 else 0.0 for ref in refs]
        r = max(rs, key=abs)
        folded = r < gate
        ver.append(f"{fc:.0f}:{r:+.2f}{'F' if folded else 'T' if r > 0.5 else '?'}")
        if not folded and r < 0.5: continue
        X = np.fft.fft(x); ff = np.fft.fftfreq(N, 1 / fs)
        comp = np.real(np.fft.ifft(X * (np.abs(np.abs(ff) - fc) < 250)))
        ph = 2 * np.pi * np.cumsum(tr) / fs
        L, hop = 4096, 512; win = np.hanning(L); sw = np.sqrt(win); u = np.linspace(-1, 1, L)
        fit = np.zeros(N); ws = np.zeros(N)
        for s0 in range(0, N - L + 1, hop):
            cs = [np.cos(ph[s0:s0 + L]), np.sin(ph[s0:s0 + L])]
            Mx = np.stack([c * u ** q for q in range(order + 1) for c in cs], 1)
            cf, *_ = np.linalg.lstsq(Mx * sw[:, None], comp[s0:s0 + L] * sw, rcond=None)
            fit[s0:s0 + L] += (Mx @ cf) * win; ws[s0:s0 + L] += win
        g = ws > 1e-6; fit[g] /= ws[g]
        if folded: out = out - fit
        else: out = out + fit * (1 / np.maximum(Aassumed(np.clip(tr, 19000, 22040)), 0.3) - 1)
    return out, ver


def wrongA(nu): return S.A(np.asarray(nu) + 200.0)          # separator believes the edge is 200 Hz lower than it is


cases = {
    "vibrato 0.5 %, one note (as before, real ADC FIR)": dict(notes=[dict(vib=.005)]),
    "  + in-band noise 20 dB below the folded line": dict(notes=[dict(vib=.005)], snr=20),
    "  + in-band noise equal to the folded line": dict(notes=[dict(vib=.005)], snr=0),
    "  treble partials 60 dB weaker, 16-bit file": dict(notes=[dict(vib=.005, top=-60)], bits=16),
    "  treble partials 60 dB weaker, 24-bit file": dict(notes=[dict(vib=.005, top=-60)], bits=24),
    "vibrato 0.1 % (3.5 cents peak to peak)": dict(notes=[dict(vib=.001)]),
    "vibrato + inharmonic B = 1e-4": dict(notes=[dict(vib=.005, B=1e-4)]),
    "glide of 3 %": dict(notes=[dict(glide=.03)]),
    "two notes, different vibrato (1860 + 1391 Hz)": dict(notes=[dict(vib=.005), dict(f0=1391.0, vib=.004, rate=4.6, seed=5)]),
    "two notes, lines >= 240 Hz apart (1860 + 1930 Hz)": dict(notes=[dict(vib=.005), dict(f0=1930.0, vib=.004, rate=4.6, seed=5)]),
    "vibrato note + steady note (1860 + 1391 Hz)": dict(notes=[dict(vib=.005), dict(f0=1391.0, vib=0., seed=5)]),
    "low note 220 Hz, vibrato (lines 220 Hz apart)": dict(notes=[dict(f0=220.0, vib=.005)], nmax=110),
    "separator assumes the ADC edge 200 Hz off": dict(notes=[dict(vib=.005)], A=wrongA),
}
print("error in 20-22.05 kHz re the target's power there, dB")
print(f"{'case':52s} {'pass':>6s} {'track':>7s} {'track+AM':>9s}   verdicts (Hz : correlation, F folded, T true, ? left)")
for name, c in cases.items():
    x = np.zeros(N); tg = np.zeros(N)
    for nt in c["notes"]:
        a = dict(f0=1860.0, B=0.0, vib=0.0, rate=5.5, slope=6.0, top=0.0, nmax=c.get("nmax", 40)); a.update(nt)
        u, v = note(a["f0"], a["B"], a["vib"], a["rate"], a["slope"], a["top"], a.get("glide", 0.0), a.get("seed", 0), a["nmax"])
        x += u; tg += v
    x *= taper; tg *= taper
    rg = np.random.default_rng(9)
    if "snr" in c:                              # noise whose power in 20-22.05k is snr dB below the folded line's; NOT in the target
        fold = S.bandpass(x - tg, 21500, 22050)
        nz = S.bandpass(rg.standard_normal(N), 20000, 22050)
        x = x + nz * np.sqrt(np.mean(fold ** 2) / np.mean(nz ** 2)) * 10 ** (-c["snr"] / 20)
    lsb = 2.0 ** -(c.get("bits", 24) - 1)
    x = x + (rg.uniform(-.5, .5, N) + rg.uniform(-.5, .5, N)) * lsb
    res = [err_db(x, tg)]
    for order in (0, 2):
        y, ver = track(x, order, Aassumed=c.get("A", S.A))
        res.append(err_db(y, tg))
    print(f"{name:52s} {res[0]:6.1f} {res[1]:7.1f} {res[2]:9.1f}   {' '.join(ver[:9])}{' ...' if len(ver) > 9 else ''}")
