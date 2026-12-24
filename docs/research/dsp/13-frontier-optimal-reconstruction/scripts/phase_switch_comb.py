# SPDX-License-Identifier: MIT
"""Cross-fading between the linear-phase and the minimum-phase version of the same 44.1k reconstruction filter:
the gain at the midpoint of the fade is |cos(dphi(f)/2)|, dphi = phase difference after aligning low frequencies.

Filters: Kaiser low-pass at fs = 88.2 kHz (2x stage, the one that sets the audio-band response; topic 04),
pass 20 kHz, stop 22.05 kHz, 120 dB, and the same at 140 dB with a narrower band (21-22.05 kHz).
Minimum phase by the folded real cepstrum of the full magnitude (FFT 2^18).
Run: python3 phase_switch_comb.py
"""
import numpy as np
from scipy import signal

FS = 88200.0
NFFT = 1 << 18

def design(fp, fsb, atten):
    ntaps, beta = signal.kaiserord(atten, (fsb - fp) / (FS / 2))
    ntaps |= 1
    return signal.firwin(ntaps, (fp + fsb) / 2, window=("kaiser", beta), fs=FS)

def min_phase(h):
    H = np.fft.fft(h, NFFT)
    logmag = np.log(np.maximum(np.abs(H), 1e-12))
    c = np.fft.ifft(logmag).real
    fold = np.zeros(NFFT)
    fold[0] = c[0]
    fold[1:NFFT // 2] = 2 * c[1:NFFT // 2]
    fold[NFFT // 2] = c[NFFT // 2]
    return np.fft.fft(fold)          # log of the min-phase response on the grid; exp() gives H_min

for fp, fsb, atten in ((20000, 22050, 120), (21000, 22050, 140)):
    h = design(fp, fsb, atten)
    f = np.fft.fftfreq(NFFT, 1 / FS)[:NFFT // 2]
    Hl = np.fft.fft(h, NFFT)[:NFFT // 2]
    Hm = np.exp(min_phase(h))[:NFFT // 2]
    band = f <= fp
    ph_l = np.unwrap(np.angle(Hl[band]))
    ph_m = np.unwrap(np.angle(Hm[band]))
    fb = f[band]
    df = fb[1] - fb[0]
    gd_l = -np.gradient(ph_l, 2 * np.pi * df)
    gd_m = -np.gradient(ph_m, 2 * np.pi * df)
    # align: delay the min-phase path so the two group delays match at 1 kHz (what a time-aligned fade does)
    align = gd_l[np.argmin(np.abs(fb - 1000))] - gd_m[np.argmin(np.abs(fb - 1000))]
    dphi = (ph_l - (ph_m - 2 * np.pi * fb * align))
    dphi -= dphi[0]
    excess = gd_m + align - gd_l
    gain = np.abs(np.cos(dphi / 2))
    print(f"\nKaiser {fp/1000:.2f}-{fsb/1000:.2f} kHz, {atten} dB, {len(h)} taps at 88.2 kHz")
    for fq in (5000, 10000, 15000, 18000, 19000, 19500, 20000):
        if fq > fp:
            continue
        i = np.argmin(np.abs(fb - fq))
        print(f"  {fq:6d} Hz: excess group delay {excess[i]*1e6:8.1f} us, phase difference {dphi[i]/np.pi:7.3f} pi, "
              f"mid-fade gain {20*np.log10(max(gain[i],1e-12)):7.1f} dB")
    crossings = np.floor((np.abs(dphi) / np.pi - 1) / 2) + 1
    print(f"  full notches (|dphi| crosses an odd multiple of pi) below {fp/1000:.2f} kHz: {int(max(crossings.max(),0))}")
    worst = np.argmin(gain[fb <= 15000]) if np.any(fb <= 15000) else 0
    print(f"  deepest mid-fade dip below 15 kHz: {20*np.log10(max(gain[fb<=15000].min(),1e-12)):.1f} dB at {fb[fb<=15000][worst]:.0f} Hz")
