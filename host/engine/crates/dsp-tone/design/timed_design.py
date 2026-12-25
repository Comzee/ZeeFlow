# SPDX-License-Identifier: MIT
"""The filter of `speakers-30-timed` (timed/stage.rs) built a second time from SciPy's Bessel functions: its gain, what it gives the ears, and other limits.
    python3 timed_design.py        a second; the first table is the reference in tests/stage.rs"""
import numpy as np
import head
RATE = 48000; N = 2048; LEAD = 288; F = np.arange(1, 24000)
ease = lambda t: (lambda t: t**3*(10+t*(6*t-15)))(np.clip(t, 0, 1))
def side(f, most):
    r = head.ratio(f); p = r/abs(r); u = np.arccosh(np.maximum(1, (1-most**2*p.real)/(most**2-1)))
    r = p*np.minimum(abs(r), np.exp(-u))*ease((24000-f)/4000); return (1-r)/(1+r)
def response(most):
    """After the window of 6 ms to each side, at every whole Hz."""
    f = np.fft.rfftfreq(N, 1/RATE); h = np.fft.irfft(np.r_[0, side(f[1:-1], most), 1]); t = np.minimum(np.arange(N), N-np.arange(N))/LEAD
    h = h*ease(1.5-1.5*t)*(t <= 1); h[0] -= h.sum(); return np.fft.rfft(np.r_[h[:N//2], np.zeros(RATE-N), h[N//2:]])[F]
def k_weight(f):
    """SOURCE: public | ITU-R BS.1770-5, Annex 1, tables 1 and 2, at 48 kHz."""
    z = np.exp(-2j*np.pi*f/48000); return abs((1.53512485958697-2.69169618940638*z+1.19839281085285*z*z)/(1-1.69065929318241*z+.73248077421585*z*z)*(1-z)**2/(1-1.99004745483398*z+.99007225036621*z*z))**2
db = lambda x: 20*np.log10(np.maximum(abs(x), 1e-12))
def gain(S):
    """Pink noise, half of its power shared: 3/4 of it is middle, 1/4 side."""
    u = (F >= 20) & (F <= 20000); w = k_weight(F[u])/F[u]; return np.sqrt(w.sum()/np.sum(w*(.75+.25*abs(S[u])**2)))
if __name__ == "__main__":
    at = np.array([200, 400, 800, 1000, 1200, 2000, 4000, 8000]); r = head.ratio(at.astype(float))
    print("two loudspeakers: Hz, level dB, time us:", *(f"({f}, {-db(v):.2f}, {-np.angle(v)/2/np.pi/f*1e6:.1f})" for f, v in zip(at, r)))
    want = head.ratio(F.astype(float)); low = (F >= 100) & (F <= 1400); all_ = (F >= 100) & (F <= 10000); w = 1/F
    rms = lambda e, u: np.sqrt(np.sum(w[u]*e[u]**2)/np.sum(w[u]))
    for limit in (12, 7, 6.0206, 5):
        S = response(10**(limit/20)); g = gain(S); near, far = g*(1+S)/2, g*(1-S)/2; q = far/near; tone = 10*np.log10(abs(near)**2+abs(far)**2)
        t = np.angle(q/want)/2/np.pi/F*1e6; u = (F >= 60) & (F <= 12000)
        print(f"near + far up to {limit:.1f} dB: gain {g:.4f} ({db(g):+.2f} dB); off in level {rms(db(q)-db(want), all_):.2f} dB, in time {rms(t, low):.2f} us; a sound on one side, both ears {tone[u].min():+.1f} to {tone[u].max():+.1f} dB, most at {F[u][tone[u].argmax()]} Hz")
