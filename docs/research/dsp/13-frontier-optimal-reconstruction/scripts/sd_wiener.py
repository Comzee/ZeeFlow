#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Sampled-data optimal (MMSE / H2 and weighted H-infinity) reconstruction of a CD-rate signal,
compared with sinc-type interpolators.  Computed here for docs/research/dsp/13-frontier-optimal-reconstruction.

Model (all densities two-sided, frequencies in Hz, everything zero-phase so delays are matched):
  analog original x_c, PSD Phi(f)                      (music model, see PHI_MODELS)
  ADC: x[n] = (a * x_c)(nT) + q[n]                    (A(f) = ADC decimation response, q = requantisation noise, var sig2)
  reconstruction x_hat(t) = sum_n x[n] T g(t - nT)    (G(f) = overall interpolator response; ideal sinc: G = rect)
Time-averaged error PSD (derived in sampled-data-hinf-and-wiener.md section 4):
  e(f) = |1 - G A|^2 Phi(f) + |G|^2 [ sum_{k!=0} |A(f-k fs)|^2 Phi(f-k fs) + T sig2 ]
MMSE optimum: G*(f) = A(f) Phi(f) / S(f),  S(f) = sum_k |A(f-k fs)|^2 Phi(f-k fs) + T sig2.

Run: python3 sd_wiener.py   (about 1 minute; prints the tables quoted in the doc)
Fixed 2026-12-21 (second run): the Kaiser rows were scaled by M (gain 16 instead of 1); the former "Hinf" columns were a
per-frequency H2 density, not the sampled-data H-infinity norm, and are now labelled so.  The exact H-infinity analysis
per alias family is sd_hinf.py.
"""
import numpy as np
from scipy import signal, fft, linalg

fs = 44100.0
T = 1.0 / fs
M = 16
fo = M * fs
FMAX = fo / 2                      # we evaluate the analog error on [0, fo/2] (ideal DAC low-pass at 352.8k)
NGRID = 2**22
f = np.linspace(0.0, FMAX, NGRID + 1)
df = f[1] - f[0]
P = int(round(fs / df))                 # grid steps per fs (= 2**19)
assert abs(P * df - fs) < 1e-6

# ---------------------------------------------------------------- music spectral models (relative PSD shape)
PHI_MODELS = {
    # Yamamoto/Nagahara's orchestral model: |F|^2, F(s) = 1/((Ts+1)(0.1Ts+1)), corners 1 kHz and 10 kHz
    "yy-orch": lambda f: 1.0 / ((1 + (f / 1e3) ** 2) * (1 + (f / 1e4) ** 2)),
    # a bright model: -20 dB/decade above 1 kHz down to 40 kHz, then -40 dB/decade (cymbals/brass, cf. Boyk 1992)
    "bright": lambda f: 1.0 / ((1 + (f / 1e3) ** 2) * (1 + (f / 4e4) ** 2)),
}
PROG_DBFS = -20.0                  # rms level of the programme in 0-20 kHz, dBFS (full-scale sine = 0 dBFS = power 0.5)


def scaled_phi(name):
    shape = PHI_MODELS[name]
    band = f <= 20000
    p_inband = 2 * np.trapezoid(shape(f[band]), f[band])        # two-sided power in |f|<20k
    target = 0.5 * 10 ** (PROG_DBFS / 10)
    c = target / p_inband
    return lambda ff: c * shape(np.abs(ff))


# ---------------------------------------------------------------- ADC decimation filter models (zero-phase amplitude)
def adc_response(kind):
    """Last decimation stage at 2fs, earlier stages ideal: A(f) = H(f) for |f| < fs, 0 beyond."""
    f2 = 2 * fs
    if kind == "halfband":      # typical delta-sigma ADC: pass 20 kHz, -6 dB at 22.05k, stop 24.1 kHz, ~110 dB
        beta = 0.1102 * (115 - 8.7)
        ntap = 4 * 60 + 3                                # odd, Kaiser half-band
        h = signal.firwin(ntap, 22050, window=("kaiser", beta), fs=f2)
    elif kind == "sharp":       # 'apodizing' style ADC: pass 20 kHz, stop 22.05 kHz, ~120 dB
        beta = 0.1102 * (125 - 8.7)
        ntap = 401
        h = signal.firwin(ntap, 21025, window=("kaiser", beta), fs=f2)
    else:
        raise ValueError(kind)
    # zero-phase amplitude on the grid f_j = j df via an FFT whose bins are exactly the grid (f2/df = 2P)
    A0 = np.zeros(NGRID + 1)
    A0[:P + 1] = zero_phase_fft(h, 2 * P)[:P + 1]
    A0[P:] = 0.0                                  # earlier decimation stages ideal: nothing at or above fs survives
    return A0


def spectra(phi0, A0, bits):
    """Because A = 0 for |f| >= fs, S(f) = g(f) + g(fs - f) on [0, fs) and is fs-periodic, g = A^2 Phi."""
    sig2 = (2.0 ** -(bits - 1)) ** 2 / 4.0            # TPDF requantisation noise variance (full scale = +-1)
    g = A0[:P + 1] ** 2 * phi0[:P + 1]
    per = g + g[::-1]                                  # one period, j = 0..P  (g[P - j])
    reps = NGRID // P
    Sp = np.concatenate([np.tile(per[:P], reps), per[:1]])
    gfull = np.zeros(NGRID + 1)
    gfull[:P + 1] = g
    alias = Sp - gfull
    S = Sp + T * sig2
    return S, alias, T * sig2


def error_terms(G, A0, phi0, alias, noise):
    return (1 - G * A0) ** 2 * phi0, G ** 2 * alias, G ** 2 * noise


BANDS = [("0-20k", 0, 20000), ("20-22.05k", 20000, 22050), ("22.05-24.1k", 22050, 24100),
         ("24.1k-352.8k", 24100, FMAX)]


def band_power(e, lo, hi):
    m = (f >= lo) & (f <= hi)
    return 2 * np.trapezoid(e[m], f[m])


def db(x):
    return 10 * np.log10(max(x, 1e-300))


def zero_phase_fft(h, nfft):
    mid = (len(h) - 1) // 2
    hp = np.zeros(nfft)
    hp[:len(h) - mid] = h[mid:]
    hp[nfft - mid:] = h[:mid]
    return np.fft.rfft(hp).real


def fir_response(h, rate):
    """zero-phase response of a symmetric FIR at 'rate' on the grid f (rate/df must be an integer)"""
    nfft = int(round(rate / df))
    return zero_phase_fft(h, nfft)[:NGRID + 1]


def kaiser_sinc(ntap_per_phase, fc, att):
    ntap = M * ntap_per_phase + 1
    beta = 0.1102 * (att - 8.7) + 0.2
    h = signal.firwin(ntap, fc, window=("kaiser", beta), fs=fo)   # unity DC gain: G is the overall response (ideal = 1)
    return h


def fir_wiener(ntap_per_phase, S, A0phi0, weight=None):
    """Least-squares (H2) optimal symmetric FIR at rate fo, minimising the analog error integral.
    Basis b_0 = 1, b_n = 2 cos(2 pi f n / fo).  R_nm = int S b_n b_m, r_n = int A Phi b_n (f in [0, fo/2])."""
    nh = (M * ntap_per_phase) // 2
    w = np.ones(NGRID + 1) if weight is None else weight
    # cosine moments via DCT-I of the integrand sampled on the uniform grid
    Sm = fft.dct(S * w, type=1) * df            # Sm[k] ~ int_0^{fo/2} S cos(2 pi f k / fo) df  (grid has k up to NGRID)
    rm = fft.dct(A0phi0 * w, type=1) * df
    # DCT-I index k corresponds to cos(pi j k / NGRID) = cos(2 pi f_j k / fo) since f_j = j fo/(2 NGRID)
    idx = np.arange(nh + 1)
    wt = np.where(idx == 0, 1.0, 2.0)
    R = 0.5 * (Sm[np.abs(idx[:, None] - idx[None, :])] + Sm[idx[:, None] + idx[None, :]]) * wt[:, None] * wt[None, :]
    r = rm[idx] * wt
    c = linalg.solve(R, r, assume_a="pos")
    h = np.concatenate([c[:0:-1], c])          # symmetric taps; K(f) = sum_n h_n cos(2 pi f n/fo)
    return h


def hinf_weighted(G, A0, phi0, alias, lo, hi):
    """Peak over f in [lo,hi] of the per-frequency H2 error density (signal + alias terms).  NOT the sampled-data
    H-infinity norm (that needs the whole alias family's matrix: sd_hinf.py)."""
    m = (f >= lo) & (f <= hi)
    dens = ((1 - G * A0) ** 2 * phi0 + G ** 2 * alias)[m]
    return np.sqrt(dens.max())


def main():
    for model in ["yy-orch", "bright"]:
        phi = scaled_phi(model)
        phi0 = phi(f)
        lost = 2 * np.trapezoid(phi0[f > 24100], f[f > 24100])
        tot = 2 * np.trapezoid(phi0, f)
        print(f"\n######## music model {model}: programme {PROG_DBFS} dBFS in 0-20k; "
              f"content above 24.1 kHz (to 352.8k) = {db(lost/0.5):.1f} dBFS ({db(lost/tot):.1f} dB re total)")
        for adc in ["halfband", "sharp"]:
            A0 = adc_response(adc)
            for bits in [16, 24]:
                S, alias, noise = spectra(phi0, A0, bits)
                Gw = A0 * phi0 / S
                designs = {
                    "ideal LPF 22.05k": (f <= 22050).astype(float),
                    "ideal LPF 21.025k": (f <= 21025).astype(float),
                    "ideal LPF 20k": (f <= 20000).astype(float),
                    "Wiener (unconstrained)": Gw,
                }
                # YY-style mismatch: a designer who assumes NO anti-alias filter (A=1, ideal sampler), same Phi
                Syy = np.zeros_like(f)
                for k in range(-12, 13):
                    Syy += phi(f - k * fs)
                Syy += noise
                designs["Wiener assuming no ADC filter (YY-type model)"] = phi0 / Syy
                if bits == 16:
                    for L in [32, 128]:
                        designs[f"Kaiser sinc 22.05k, {L} taps/phase, 160 dB"] = fir_response(
                            kaiser_sinc(L, 22050 * 0.985, 160), fo)
                        designs[f"FIR Wiener, {L} taps/phase"] = fir_response(
                            fir_wiener(L, S, A0 * phi0), fo)
                print(f"\n=== ADC {adc}, source {bits}-bit TPDF.  Error power by band and term, dBFS "
                      f"(sig = |1-GA|^2 Phi, alias/img = |G|^2 aliases, noise = |G|^2 T sig2)")
                print(f"{'design':48s} " + " ".join(f"{b[0]:>22s}" for b in BANDS) + f" {'total(0-352.8k)':>16s}"
                      f" {'pkdens 0-20k':>12s} {'pkdens 20-24.1k':>15s}")
                for name, G in designs.items():
                    es, ea, en = error_terms(G, A0, phi0, alias, noise)
                    cells = []
                    for _, lo, hi in BANDS:
                        cells.append(f"{db(band_power(es,lo,hi)/0.5):6.1f}/{db(band_power(ea,lo,hi)/0.5):6.1f}/"
                                     f"{db(band_power(en,lo,hi)/0.5):6.1f}")
                    totp = sum(band_power(x, 0, FMAX) for x in (es, ea, en))
                    hi1 = hinf_weighted(G, A0, phi0, alias, 0, 20000)
                    hi2 = hinf_weighted(G, A0, phi0, alias, 20000, 24100)
                    print(f"{name:48s} " + " ".join(f"{c:>22s}" for c in cells) + f" {db(totp/0.5):16.2f}"
                          f" {20*np.log10(hi1):11.1f} {20*np.log10(hi2):13.1f}")
                # where does the Wiener filter sit?
                for fr in [10000, 18000, 20000, 21000, 22050, 23000, 24100, 30000]:
                    i = int(round(fr / df))
                    print(f"   Wiener gain at {fr:6d} Hz: {20*np.log10(max(Gw[i],1e-30)):8.2f} dB   "
                          f"(A = {20*np.log10(max(abs(A0[i]),1e-30)):8.2f} dB)")


if __name__ == "__main__":
    main()
