# SPDX-License-Identifier: MIT
"""How much audible-band intermodulation can ultrasonic content create in a weakly nonlinear analogue stage?
(computed here; analytic, checked by a short simulation).

Nonlinearity: y = x + a2 x^2 + a3 x^3, x in units of full scale (FS sine peak = 1).
  HD2 of a full-scale sine = a2/2,  HD3 = a3/4  (amplitude ratios).
Cases:
  A. two ultrasonic tones (e.g. cymbal partials or images) at f1, f2 with amplitudes A1, A2:
     difference tone f2-f1 amplitude = a2 A1 A2; third-order 2f1-f2 amplitude = (3/4) a3 A1^2 A2.
  B. band-limited Gaussian noise (e.g. a high-order shaper's ultrasonic noise, or DSD's) of rms s over a band of
     width W: second-order difference products land in 0..W with power a2^2 s^4 spread as a triangle
     (density 2 (W - f) / W^2 per Hz); power in 0..20 kHz = a2^2 s^4 * (2*20e3/W - (20e3/W)^2).
Printed in dB re a full-scale sine (FS sine power = 1/2).
Run: python3 ultrasonic_imd.py
"""
import numpy as np

def db_amp(a):
    return 20 * np.log10(a)

def case_a(hd2_db, hd3_db, A1, A2):
    a2 = 2 * 10 ** (hd2_db / 20); a3 = 4 * 10 ** (hd3_db / 20)
    return db_amp(a2 * A1 * A2), db_amp(0.75 * a3 * A1 * A1 * A2)

def case_b(hd2_db, s_dbfs, W):
    a2 = 2 * 10 ** (hd2_db / 20)
    s = 10 ** (s_dbfs / 20) / np.sqrt(2)  # dBFS rms re FS sine rms -> absolute rms
    p = a2 ** 2 * s ** 4 * (2 * 20e3 / W - (20e3 / W) ** 2)
    return 10 * np.log10(p / 0.5)

def sim_check():
    # every tone sits exactly on a bin (the first version did not: Hann scalloping made it read 1.3 dB low)
    fs = 2_822_400; n = 1_411_200
    t = np.arange(n) / fs
    A = 10 ** (-20 / 20)
    x = A * np.sin(2 * np.pi * 25e3 * t) + A * np.sin(2 * np.pi * 26e3 * t)
    a2 = 2 * 10 ** (-40 / 20)
    y = x + a2 * x ** 2
    Y = np.abs(np.fft.rfft(y * np.hanning(n))) / (n / 4)
    f = np.fft.rfftfreq(n, 1 / fs)
    k = np.argmin(abs(f - 1e3))
    return db_amp(Y[k - 3:k + 4].max())

if __name__ == "__main__":
    print("A. two tones at -20 dBFS each (e.g. 25 and 26 kHz): audible-band products, dBFS")
    for label, hd2, hd3 in (("good amplifier (HD2 -90, HD3 -100 dB at FS)", -90, -100),
                            ("typical DAC/preamp (HD2 -110, HD3 -110)", -110, -110),
                            ("tweeter driven near its limit at ultrasound (HD2 -40, HD3 -50)", -40, -50),
                            ("tweeter, moderate (HD2 -50, HD3 -60)", -50, -60)):
        d2, d3 = case_a(hd2, hd3, 0.1, 0.1)
        print(f"  {label}: f2-f1 {d2:7.1f} dBFS, 2f1-f2 (24 kHz, stays ultrasonic here) {d3:7.1f} dBFS")
    print(f"  simulation check, HD2 -40 dB: 1 kHz product {sim_check():7.1f} dBFS (analytic {case_a(-40, -200, 0.1, 0.1)[0]:.1f})")
    print()
    print("B. ultrasonic noise band: second-order products falling in 0-20 kHz, dB re FS sine")
    for label, s_db, W in (("strong shaper noise (a stress case), -60 dBFS rms over 200-350 kHz", -60, 150e3),
                           ("DSD64-class noise, about -40 dBFS rms over 30-100 kHz (order-of-magnitude assumption)", -40, 70e3),
                           ("hi-res music ultrasonics, -30 dBFS rms over 20-40 kHz (loud cymbal-like, assumption)", -30, 20e3)):
        for hd2 in (-90, -60, -40):
            print(f"  {label}; HD2 {hd2} dB: {case_b(hd2, s_db, W):7.1f} dB")
