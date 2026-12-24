# SPDX-License-Identifier: MIT
"""How long and what shape must a gain change be, so that it makes no audible click?

A gain g(t) that moves from g0 to g1 multiplies a tone of frequency f0. What is heard as a click is the energy the
move throws onto other frequencies. With g' = (g1-g0) k(t/T)/T, k the unit-area slope of the shape, the spectrum at
distance v from the tone is exactly (g1-g0) K(vT) / (2 pi v): the shape decides how fast K falls, T scales it.

Audibility: the energy in one auditory filter (ERB) against the threshold in quiet held for 200 ms, the time over which
the ear adds up energy near threshold. Masking by the music is ignored, so the result is on the safe side.
"""
import numpy as np

# median threshold of hearing, ISO 389-7:2005 Table 1
F = np.array([20,50,100,200,500,1000,2000,3000,4000,6000,8000,10000,12500,14000,16000,18000.])
T = np.array([78.5,44.0,26.5,14.4,4.4,2.4,-1.3,-5.8,-5.4,4.3,12.6,13.9,12.3,18.4,40.2,73.2])
thr = lambda f: np.interp(np.log(f), np.log(F), T)
erb = lambda f: 24.7*(4.37*f/1000+1)          # Glasberg & Moore
FULL_SCALE_SPL = 110.0                        # a loud system: full-scale sine = 110 dB SPL
INTEGRATION = 0.2                             # s

x = (np.arange(20000)+0.5)/20000
SHAPES = {                                    # slope k(x) on 0..1, unit area
    "linear":        np.ones_like(x),
    "raised cosine": np.pi/2*np.sin(np.pi*x),
    "cubic":         6*x*(1-x),
    "quintic":       30*(x*(1-x))**2,
    "septic":        140*(x*(1-x))**3,
    "nonic":         630*(x*(1-x))**4,
}

PAD = 32                                      # the spectrum of a slope, tabulated every 1/32 of an offset step
TABLES = {}

def spectrum(k, u):
    """|K(u)|, u = frequency offset times ramp length, read from a zero-padded FFT of the slope."""
    key = k.tobytes()
    if key not in TABLES:
        TABLES[key] = np.abs(np.fft.rfft(k, PAD*len(k)))/len(k)
    table = TABLES[key]
    return np.interp(np.abs(u)*PAD, np.arange(len(table)), table)

def margin(k, ms, f0, step=1.0):
    """Highest ERB level above threshold, dB, at frequencies more than one ERB away from the tone (negative: inaudible)."""
    t = ms/1000
    centres = np.geomspace(20, 16000, 120)
    centres = centres[np.abs(centres-f0) > erb(centres)/2 + erb(f0)]
    worst = -999, 0
    for c in centres:
        f = np.linspace(c-erb(c)/2, c+erb(c)/2, 33)
        f = f[f > 1]
        v = f-f0
        dens = 2*(0.5*step*spectrum(k, v*t)/(2*np.pi*v))**2          # one-sided energy density, amplitude-1 tone
        energy = dens.mean()*(f[-1]-f[0])
        ref = 0.5*10**((thr(c)-FULL_SCALE_SPL)/10)*INTEGRATION
        worst = max(worst, (10*np.log10(energy/ref+1e-30), c))
    return worst

if __name__ == "__main__":
    print(f"Full scale = {FULL_SCALE_SPL:.0f} dB SPL. Tone at full scale, gain 1 -> 0 (mute).")
    print("Highest splatter in one ERB, dB re the median threshold in quiet, worst of tones 30, 50, 100, 200, 1000, 4000 Hz")
    lengths = [5, 10, 20, 30, 40, 50, 75, 100, 200, 400]
    print("shape          " + "".join(f"{l:>8d} ms" for l in lengths))
    tones = [30, 50, 100, 200, 1000, 4000]
    for name, k in SHAPES.items():
        row = [max(margin(k, l, f0)[0] for f0 in tones) for l in lengths]
        print(f"{name:14s} " + "".join(f"{r:11.1f}" for r in row))
    print("\nThe same, per tone, nonic:")
    print("tone Hz        " + "".join(f"{l:>8d} ms" for l in lengths))
    for f0 in tones:
        print(f"{f0:<14d} " + "".join(f"{margin(SHAPES['nonic'], l, f0)[0]:11.1f}" for l in lengths))
    print("\nA 1 dB step (0 -> -1 dB), nonic, worst tone:")
    s = 1-10**(-1/20)
    print("               " + "".join(f"{max(margin(SHAPES['nonic'], l, f0, s)[0] for f0 in tones):11.1f}" for l in lengths))
    print("\nNo ramp at all (a jump), gain 1 -> 0: "
          f"{max(margin(np.where(np.arange(len(x))==0, len(x), 0.), 1e-3, f0)[0] for f0 in tones):.1f} dB above threshold")
    print("\nThe limiter's way down, 3 dB in 5 ms: the shape makes little difference to a bass tone and much to a high one")
    print("shape          " + "".join(f"{f0:>8d} Hz" for f0 in tones))
    for name, k in SHAPES.items():
        print(f"{name:14s} " + "".join(f"{margin(k, 5, f0, 1-10**(-3/20))[0]:11.1f}" for f0 in tones))
