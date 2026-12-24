# SPDX-License-Identifier: MIT
"""Pre-ringing of 44.1k -> 352.8k (8x) reconstruction filters, measured where hearing would have to detect it
(computed here).

Filters (all designed at the output rate 352.8 kHz, gain 8 so a 44.1 kHz impulse of 1.0 peaks near 1.0):
  LONG  linear-phase Kaiser-windowed sinc, cutoff 21.025 kHz, 32767 taps (span ~93 ms), beta 14
        (a stand-in for a 'million-tap class' filter: transition ~0.1 kHz wide; NOT the exact sinc-Mx).
  SHORT linear-phase Kaiser sinc, cutoff 22.05 kHz, transition ~20-24.1 kHz, 601 taps (DAC-chip class).
  MIN   minimum-phase version of LONG (homomorphic, folded cepstrum): no pre-ringing by construction.
Inputs at 44.1 kHz:
  IMP   one full-scale sample (flat spectrum to 22.05 kHz: the worst case, every bit of the transition band excited).
  CLICK a 20-us raised-cosine pulse made at 352.8 kHz, decimated to 44.1 kHz through a 'mastering SRC' linear-phase
        filter (cutoff 20.9 kHz, transition to 22.05 kHz) - i.e. what a real 44.1 kHz file of a sharp transient holds.
For each output: pre-ring envelope (dB re main peak) at given times before the peak, the frequency of the pre-ring,
and how much of the pre-ring energy lies below 18 kHz (the part that can reach an adult ear at music levels).
Run: python3 preringing_audibility.py
"""
import numpy as np
from scipy import signal

FS_IN = 44100
L = 8
FS = FS_IN * L


def kaiser_sinc(ntaps, fc, beta):
    n = np.arange(ntaps) - (ntaps - 1) / 2
    h = 2 * fc / FS * np.sinc(2 * fc / FS * n) * np.kaiser(ntaps, beta)
    return h * L


def minphase(h, nfft=2 ** 20):
    H = np.fft.fft(h, nfft)
    logmag = np.log(np.maximum(np.abs(H), 1e-14))
    c = np.fft.ifft(logmag).real
    w = np.zeros(nfft); w[0] = 1; w[1:nfft // 2] = 2; w[nfft // 2] = 1
    hm = np.fft.ifft(np.exp(np.fft.fft(c * w))).real
    return hm[:len(h)]


def upsample(x, h):
    u = np.zeros(len(x) * L); u[::L] = x
    return signal.fftconvolve(u, h)


def make_click():
    t = np.arange(-int(0.0002 * FS), int(0.0002 * FS) + 1) / FS
    w = 20e-6
    p = np.where(np.abs(t) < w / 2, 0.5 * (1 + np.cos(2 * np.pi * t / w)), 0.0)
    src = np.zeros(int(0.2 * FS)); c = len(src) // 2
    src[c - len(p) // 2: c - len(p) // 2 + len(p)] = p
    hd = kaiser_sinc(16383, 20900, 12) / L  # decimation filter at the high rate
    y = signal.fftconvolve(src, hd, mode="same")[::L]
    return y / np.max(np.abs(y))


def describe(name, y, t0):
    """envelope (dB re output peak) at fixed times before t0, the sample at which the event 'arrives'
    (centre tap for a linear-phase filter, the first tap for a minimum-phase one)."""
    pk = np.max(np.abs(y))
    env = np.abs(y)  # peak |y| in a +-40-sample (+-0.11 ms) window; a Hilbert envelope would leak acausally
    out = [name]
    for ms in (0.1, 0.5, 1.0, 5.0, 20.0):
        j = t0 - int(ms * 1e-3 * FS)
        seg = env[max(0, j - 40): j + 40]
        out.append(f"-{ms}ms:{20*np.log10(np.max(seg)/pk + 1e-30):7.1f}")
    pre = y[: t0 - int(0.1e-3 * FS)] * np.hanning(t0 - int(0.1e-3 * FS))
    e_pre = np.sum(pre ** 2)
    if e_pre > 1e-30:
        P = np.abs(np.fft.rfft(pre, 2 ** 18)) ** 2
        f = np.fft.rfftfreq(2 ** 18, 1 / FS)
        out.append(f"pre(>0.1ms) energy {10*np.log10(e_pre/np.sum(y**2)):6.1f} dB re total, at {f[np.argmax(P)]/1e3:5.2f} kHz,"
                   f" part <18 kHz {10*np.log10(np.sum(P[f<18000])/np.sum(P)+1e-30):6.1f} dB")
    else:
        out.append("no energy before the event")
    print("  " + " | ".join(out))


def inband_difference(ya, da, yb, db, fcut):
    """rms of (ya - yb) after an ideal low-pass at fcut, aligned by bulk delays (db may be fractional, in samples),
    re rms of ya below fcut."""
    ia, ib = int(da), int(np.floor(db))
    n = min(len(ya) - ia, len(yb) - ib)
    a = ya[ia:ia + n]; b = yb[ib:ib + n]
    N = 2 ** int(np.ceil(np.log2(n)))
    A = np.fft.rfft(a, N); B = np.fft.rfft(b, N)
    f = np.fft.rfftfreq(N, 1 / FS)
    B = B * np.exp(2j * np.pi * f * (db - ib) / FS)
    m = f < fcut
    return 10 * np.log10(np.sum(np.abs(A[m] - B[m]) ** 2) / np.sum(np.abs(A[m]) ** 2) + 1e-300)


def group_delay_table(h, label):
    w, gd = signal.group_delay((h, [1.0]), w=np.array([1e3, 5e3, 10e3, 15e3, 18e3, 19e3, 20e3, 20.5e3, 20.8e3]), fs=FS)
    print(f"  {label} group delay (ms) relative to its 1 kHz value: " +
          ", ".join(f"{x/1e3:g}k:{(g-gd[0])/FS*1e3:+.3f}" for x, g in zip(w, gd)))


if __name__ == "__main__":
    long_ = kaiser_sinc(32767, 21025, 14)
    short = kaiser_sinc(601, 22050, 9)
    mn = minphase(long_)
    for name, h in (("LONG", long_), ("SHORT", short), ("MIN", mn)):
        w, H = signal.freqz(h / L, worN=2 ** 16, fs=FS)
        def at(f): return 20 * np.log10(abs(H[np.argmin(abs(w - f))]) + 1e-30)
        print(f"{name:5s} taps={len(h)}: |H| at 20k {at(20000):+.3f} dB, 21k {at(21000):+.2f}, 21.5k {at(21500):+.1f},"
              f" 22.05k {at(22050):+.1f}, 24.1k {at(24100):+.1f} dB")
    x_imp = np.zeros(8192); x_imp[4096] = 1.0
    x_clk = make_click()
    dl, ds = (len(long_) - 1) // 2, (len(short) - 1) // 2
    for iname, x in (("IMP", x_imp), ("CLICK", x_clk)):
        ev = int(np.argmax(np.abs(x))) * L
        print(f"input {iname}: max |y| (dB re output peak) within +-0.11 ms of times before the event")
        yl, ys, ym = upsample(x, long_), upsample(x, short), upsample(x, mn)
        gd_m = signal.group_delay((mn, [1.0]), w=np.array([500.0]), fs=FS)[1][0]  # min-phase bulk delay at LF
        describe(f"{iname}/LONG ", yl, ev + dl)
        describe(f"{iname}/SHORT", ys, ev + ds)
        describe(f"{iname}/MIN  ", ym, ev)
        for fc in (16000, 18000, 20000):
            print(f"  below {fc/1e3:g} kHz: LONG-SHORT difference {inband_difference(yl, dl, ys, ds, fc):7.1f} dB"
                  f" (re in-band signal)")
        # LONG vs MIN differ in phase across the band (a waveform difference comparable to the signal itself is
        # expected); the audibility-relevant measure is the group-delay deviation printed at the end.
    group_delay_table(mn[:8192 * 4], "MIN")


def apodizing_study():
    """Apodizing: a playback filter whose transition lies BELOW the mastering filter's (20.9 kHz here) replaces the
    ringing baked into the 44.1 kHz file by its own. Compare pre-ring of the CLICK input at fixed times."""
    x = make_click()
    ev = int(np.argmax(np.abs(x))) * L
    print("apodizing study, CLICK input (mastering filter cutoff 20.9 kHz baked in):")
    for name, ntaps, fc, beta in (("APOD-sharp  fc 20.4k, ~0.4k wide", 32767, 20400, 14),
                                  ("APOD-medium fc 20.0k, ~1.6k wide", 4095, 20000, 12),
                                  ("APOD-gentle fc 19.5k, ~4k wide  ", 1301, 19500, 10)):
        h = kaiser_sinc(ntaps, fc, beta)
        w, H = signal.freqz(h / L, worN=2 ** 16, fs=FS)
        def at(f): return 20 * np.log10(abs(H[np.argmin(abs(w - f))]) + 1e-30)
        y = upsample(x, h)
        print(f"  {name}: |H| 16k {at(16000):+.3f}, 18k {at(18000):+.3f}, 19k {at(19000):+.2f}, 20k {at(20000):+.2f},"
              f" 20.9k {at(20900):+.1f} dB")
        describe(f"   CLICK/{name[:11]}", y, ev + (ntaps - 1) // 2)


if __name__ == "__main__":
    apodizing_study()
