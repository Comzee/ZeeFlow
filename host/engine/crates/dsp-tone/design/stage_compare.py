# SPDX-License-Identifier: MIT
"""The stage and the cross-feeds, as the program runs them, by the same yardsticks. Everything here comes out of the running code:
    cargo build --release -p dsp-tone --example tone      first, in host/engine
    python3 stage_compare.py [rate=44100]                 under a minute after the first time, when the music has to be made

1. Pulses: tone of the middle, level and time between the ears against two loudspeakers at 30 degrees, in just noticeable differences.
2. Six music-like tracks: how much higher they peak, what the limiter had to do, and how alike in loudness "on" and "off" are by three views.
"""
import pathlib, subprocess, sys, tempfile
import numpy as np
from scipy.signal import fftconvolve, resample_poly
import head
import stage_model as sm
from programme import tracks, true_peak, FS

TONE = pathlib.Path(__file__).resolve().parents[3] / "target/release/examples/tone"
KINDS = {
    "cross-feed, middle=softer": "crossfeed out0 out1",
    "cross-feed, middle=kept": "crossfeed out0 out1 middle=kept",
    "stage": "stage out0 out1",
    "stage, room=yes": "stage out0 out1 room=yes",
}
found = {}
LATE = 1000    # the pulse is not the first sample: `tone whole` takes the common delay off, and the side starts before that
o = dict(a.split("=") for a in sys.argv[1:]); RATE = int(o.get("rate", 44100))


def run(text, x, rate, off=False):
    """Stereo x through the whole part as the host builds it. The options line keeps the level as it is; what is taken off is asked for apart."""
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d); (d / "s.tone").write_text(text + "\n"); np.asarray(x).T.astype("<f8").tofile(d / "in")
        said = subprocess.run([TONE, "whole", d / "s.tone", str(rate), d / "in", d / "out", *(["headphones=off"] if off else [])], capture_output=True, text=True, check=True).stdout
        return np.fromfile(d / "out", "<f8").reshape(-1, 2).T, said


def k_weighted(x):
    """Level by ITU-R BS.1770 without its gate, at 48 kHz."""
    from scipy.signal import lfilter
    y = resample_poly(x, 160, 147, axis=1) if FS == 44100 else x
    y = lfilter([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, .73248077421585], y)
    y = lfilter([1, -2, 1], [1, -1.99004745483398, .99007225036621], y)
    return 10 * np.log10(np.mean(y * y, 1).sum())


def bass(x):
    X = np.abs(np.fft.rfft(x))**2; f = np.fft.rfftfreq(x.shape[1], 1 / FS); return 10 * np.log10(X[:, (f > 20) & (f < 120)].sum() / x.shape[1])


HEADS = {"8 cm, 90, 30": dict(radius=.080, ear=90., angle=30.), "8.75 cm, 90, 30": dict(radius=.0875, ear=90., angle=30.), "9.5 cm, 100, 30": dict(radius=.095, ear=100., angle=30.),
         "8.75, 100, 22": dict(radius=.0875, ear=100., angle=22.), "8.75, 100, 40": dict(radius=.0875, ear=100., angle=40.)}
def away(r, f, w, radius, ear, angle):
    """Level and time between the ears against one head, loudspeakers 2 m away."""
    fine = np.geomspace(20, 20000, 500); q = head.ratio(fine, radius=radius, ear=ear, metres=2., angle=angle)
    ild = np.interp(f, fine, 20 * np.log10(abs(q))); t = np.interp(f, fine, np.unwrap(np.angle(q)))
    e = ((20 * np.log10(abs(r)) - ild) / sm.JND_ILD)**2 + (np.angle(r * np.exp(-1j * t)) / 2 / np.pi / f / sm.jnd_itd(f))**2
    return np.sum(w * e)


CENTRES = (10**(np.arange(1.55, 38, .5) / 21.4) - 1) / 4.37e-3
def excitation(x):
    """Power in auditory bands with their real skirts (roex), 60 ms at a time, at each ear; 75 dB SPL for the whole track."""
    n = 4096; w = np.hanning(n); f = np.fft.rfftfreq(n, 1 / FS); p = 4 * np.abs(f - CENTRES[:, None]) / sm.erb(CENTRES[:, None]); W = (1 + p) * np.exp(-p)
    frames = [x[:, i:i + n] * w for i in range(0, x.shape[1] - n, n // 2)]; P = np.abs(np.fft.rfft(np.stack(frames), axis=2))**2
    return P @ W.T
THR = np.interp(CENTRES, [50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500], [28.18, 23.9, 19.2, 15.68, 12.67, 10.09, 8.08, 6.3, 5.3, 4.5, 3.63])
def loudness(E, inhibited):
    """Of one track: mean over its moments. With the skirts, moment by moment, for two ears (Moore and Glasberg 2007), or simply added up."""
    G = 10**((3.63 - THR) / 10); a = np.interp(3.63 - THR, [-25, -20, -15, -10, -5, 0], [.26692, .25016, .23679, .22228, .21055, .2]); A = np.interp(3.63 - THR, [-25, -20, -15, -10, -5, 0], [8.8, 7.6, 6.6, 5.8, 5.2, 4.62])
    N = np.maximum((G * E + A)**a - A**a, 1e-12); l, r = N[:, 0], N[:, 1]
    if not inhibited: return (l + r).sum(1).mean()
    held = lambda x, y: x * .5 * (1 + (1 / np.cosh(np.minimum(y / x, 300)))**1.5978); return (held(l, r) + held(r, l)).sum(1).mean()
def louder(E, ref, inhibited):
    """dB by which `ref` has to be turned up to be as loud as E."""
    want = loudness(E, inhibited); a, b = -20., 20.
    for _ in range(30):
        m = (a + b) / 2
        if loudness(ref * 10**(m / 10), inhibited) < want: a = m
        else: b = m
    return m


if __name__ == "__main__":
    f = np.geomspace(60, 16000, 260); w = sm.weight(f); at = lambda h: np.array([np.sum(h * np.exp(-2j * np.pi * v / RATE * (np.arange(len(h)) - LATE))) for v in f])
    n = RATE // 8; x = np.zeros((2, n)); x[0, LATE] = .25
    print(f"at {RATE} Hz, 60 Hz to 16 kHz, auditory bands counting alike\n{'':28s}{'middle, dB':>18s}{'ILD off':>9s}{'ITD off':>9s}{'side tone':>10s}   rms, in just noticeable differences;  J = sum of squares;  level taken off")
    for k, text in KINDS.items():
        y, _ = run("options trim=off\n" + text, x, RATE); near, far = at(y[0]) * 4, at(y[1]) * 4
        if "room" in k:
            y2, _ = run("options trim=off\n" + text, x[::-1], RATE); a, b = near + at(y2[0]) * 4, far + at(y2[1]) * 4
            g = np.linspace(-.5, .5, 25); band = lambda h: np.array([np.mean([abs(np.sum(h * np.exp(-2j * np.pi * (c + e * sm.erb(c)) / RATE * (np.arange(len(h)) - LATE))))**2 for e in g]) for c in np.geomspace(60, 15000, 60)])
            L, R = band(4 * (y[0] + y2[0])), band(4 * (y[1] + y2[1])); show = lambda p: f"{10*np.log10(p).min():+.2f} to {10*np.log10(p).max():+.2f}"
            print(f"{k:28s}middle in auditory bands: left ear {show(L)}, right ear {show(R)}, both ears together {show((L+R)/2)} dB"); continue
        r = far / near; e = sm.terms((1 - r) / (1 + r), f); t = [20 * np.log10(abs(near) + abs(far)), 10 * np.log10(abs(near)**2 + abs(far)**2)]
        c = np.sqrt(sum(np.sum(w * (u - np.sum(w * u))**2) for u in t) / 2); mid = 20 * np.log10(abs(near + far)); lvl, tim = (np.sqrt(np.sum(w * v)) for v in e[:2])
        off = subprocess.run([TONE, "show", "/dev/stdin", str(RATE)], input="pipe in0 > out0\npipe in1 > out1\n" + text + "\n", capture_output=True, text=True).stdout.split("taken off all outputs: ")[-1].split(" dB")[0] if "cross" in k else "0.00"
        print(f"{k:28s}{mid.min():+8.2f} to {mid.max():+5.2f}{lvl:9.2f}{tim:9.2f}{c:10.2f}   J {lvl**2+tim**2+c*c:6.2f};  off {off} dB;  side: pressure {t[0].min():+.2f} to {t[0].max():+.2f}, power {t[1].min():+.2f} to {t[1].max():+.2f} dB")
        ild, ph, _ = sm.cues((1 - r) / (1 + r), f); I, T, _ = sm.target(f)
        found[k] = r
        for hz in (100, 300, 700, 1000, 2000, 5000, 10000): i = np.argmin(abs(f - hz)); print(f"      {hz:6d} Hz: ILD {ild[i]:5.1f} dB, loudspeakers {I[i]:4.1f};  phase as time {-ph[i]/2/np.pi/f[i]*1e6:4.0f} us, loudspeakers {T[i]*1e6:4.0f}")
    print(f"\nother heads and other places of the loudspeakers: J without the tone at the side; radius of the head, place of the ears, angle of the loudspeakers\n{'':28s}" + "".join(f"{n:>16s}" for n in HEADS))
    for k, r in found.items(): print(f"{k:28s}" + "".join(f"{away(r, f, w, **h):16.1f}" for h in HEADS.values()))
    T = tracks(); print(f"\n{'':36s}" + "".join(f"{k[:15]:>17s}" for k in T))
    for k, text in KINDS.items():
        out = {}; said = {}
        for name, x in T.items(): out[name], said[name] = run("options trim=off\n" + text, np.pad(x, ((0, 0), (0, FS // 10))) * .5, FS)
        print(f"{k:28s}peak   " + "".join(f"{true_peak(out[n]*2)-true_peak(x):+17.2f}" for n, x in T.items()))
        print(f"{'':20s}  20-120 Hz, power  " + "".join(f"{bass(out[n])-bass(x*.5):+17.2f}" for n, x in T.items()))
        if "stage" in k:
            lim = {n: run(text, x, FS)[1].split("times, ")[1].split(" dB")[0] for n, x in T.items()}; print(f"{'':20s}   its limiter took " + "".join(f"{lim[n]:>17s}" for n in T))
            plain = {n: run(text, np.pad(x, ((0, 0), (0, FS // 10))) * .5, FS, off=True)[0] for n, x in T.items()}
        else: plain = {n: x * .5 for n, x in T.items()}
        d = {n: k_weighted(out[n]) - k_weighted(plain[n]) for n in T}; print(f"{'':20s}louder than off, K " + "".join(f"{d[n]:+17.2f}" for n in T))
        cal = {n: 10**7.5 / excitation(x).sum((1, 2)).mean() for n, x in T.items()}; E = {n: (excitation(out[n]) * 4 * cal[n], excitation(plain[n][:, :out[n].shape[1]]) * 4 * cal[n]) for n in T}
        for label, how in (("two ears", True), ("ears added", False)): print(f"{'':20s}    model, {label:11s}" + "".join(f"{louder(*E[n], how):+17.2f}" for n in T))
