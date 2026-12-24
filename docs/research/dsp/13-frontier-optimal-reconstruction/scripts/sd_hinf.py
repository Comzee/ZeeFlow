#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Sampled-data H-infinity and H2 reconstruction of a 44.1 kHz file, solved exactly per alias family.
Computed here for docs/research/dsp/13-frontier-optimal-reconstruction (sampled-data-hinf-and-wiener.md sections 3-5).

Setting (frequency domain, non-causal limit = unlimited delay/preview, ideal output stage):
  w (white, unit PSD) -> F (music model, |F|^2 = Phi) -> x_c -> ADC decimator A -> sampler at fs -> + q (requantisation)
  -> reconstruction G (overall interpolator response, unity = ideal) -> x_hat.  Error e = W_e (T x_c - x_hat), where the
  target T is either the acoustic signal itself (T = 1) or the acoustic signal band-limited to fs/2 (T = rect).
For a base frequency f in (0, fs/2) the alias family nu_k = {f + k fs} couples only within itself.  The family's
error operator is   E(f) = W [ diag(T_k F_k) , 0 ] - W g c^T,   g_k = G(nu_k),  c = [A_k F_k ..., sqrt(N0)].
  H-infinity norm  = sup_f sigma_max(E(f))      (worst-case gain from w and q to e)
  H2 (power)       = integral_f ||E(f)||_F^2    (mean-square error for the stationary model)
Parrott: min_g sigma_max(E(f)) = sigma_max(W D P_perp(c)), attained by g = D conj(c)/||c||^2  = the Wiener filter.
So for unconstrained (long, delayed) filters the H-infinity optimum and the H2 optimum coincide (one of the H-inf
optima is the Wiener filter); they differ only under length/causality constraints.  This script checks that
numerically and tabulates every design's worst-case gain.

Run: python3 sd_hinf.py   (seconds; small arrays only)
"""
import numpy as np
from scipy import signal

fs = 44100.0
T = 1.0 / fs
M = 16
FMAX = M * fs / 2          # analog error evaluated to 352.8 kHz (ideal output stage beyond)
NF = 2205                  # base-frequency grid on (0, fs/2): 10 Hz steps
fbase = (np.arange(NF) + 0.5) * (fs / 2) / NF

PHI = {
    "yy-orch": lambda f: 1.0 / ((1 + (f / 1e3) ** 2) * (1 + (f / 1e4) ** 2)),   # Yamamoto et al. 2012 example
    "bright": lambda f: 1.0 / ((1 + (f / 1e3) ** 2) * (1 + (f / 4e4) ** 2)),
}
PROG_DBFS = -20.0


def scale(shape):
    fg = np.linspace(0, 20000, 200001)
    p = 2 * np.trapezoid(shape(fg), fg)
    return (0.5 * 10 ** (PROG_DBFS / 10)) / p


def adc_taps(kind):
    f2 = 2 * fs
    if kind == "halfband":       # pass 20 kHz, -6 dB at 22.05 kHz, stop 24.1 kHz (PCM1804-class)
        return signal.firwin(243, 22050, window=("kaiser", 0.1102 * (115 - 8.7)), fs=f2), f2
    if kind == "sharp":          # pass ~20.5 kHz, stop 22.05 kHz
        return signal.firwin(401, 21025, window=("kaiser", 0.1102 * (125 - 8.7)), fs=f2), f2
    raise ValueError(kind)


def zp_resp(h, rate, nu):
    """zero-phase amplitude of a symmetric FIR h (odd length) at frequencies nu (Hz)"""
    mid = (len(h) - 1) // 2
    n = np.arange(-mid, mid + 1)
    return np.cos(2 * np.pi * np.outer(np.atleast_1d(nu), n) / rate) @ h


def family(f):
    ks = np.arange(-M - 1, M + 1)          # one alias family: f + k fs (its conjugate family -f - k fs is redundant)
    nu = f + ks * fs
    return nu[np.abs(nu) < FMAX]


def main():
    nu0 = family(fbase[0])
    K = len(nu0)
    NUS = np.array([family(f) for f in fbase])            # NF x K
    assert NUS.shape[1] == K
    absnu = np.abs(NUS)
    for model in ["yy-orch", "bright"]:
        shape = PHI[model]
        c0 = scale(shape)
        Fk = np.sqrt(c0 * shape(absnu))                    # spectral factor amplitude, PSD two-sided
        Fpeak = np.sqrt(c0 * shape(0.0))
        for adc in ["halfband", "sharp"]:
            h, f2 = adc_taps(adc)
            A = np.where(absnu < fs, zp_resp(h, f2, absnu.ravel()).reshape(absnu.shape), 0.0)
            for bits in [16, 24]:
                N0 = T * (2.0 ** -(bits - 1)) ** 2 / 4.0   # TPDF requantisation noise, two-sided PSD
                S = (A ** 2 * Fk ** 2).sum(axis=1) + N0    # PSD of the samples (fs-periodic)
                S_yy = (Fk ** 2).sum(axis=1) + N0          # what a designer assuming NO anti-alias filter expects
                designs = {
                    "ideal LPF 22.05k": (absnu <= 22050).astype(float),
                    "ideal LPF 21.025k": (absnu <= 21025).astype(float),
                    "ideal LPF 20k": (absnu <= 20000).astype(float),
                    "Wiener, true ADC model": A * Fk ** 2 / S[:, None],
                    "Wiener, no-ADC model (YY-type)": Fk ** 2 / S_yy[:, None],
                }
                print(f"\n=== model {model}, ADC {adc}, {bits}-bit source.  Worst-case gain sup sigma_max(E) in dB re the "
                      f"model's peak amplitude F(0); per target/weighting")
                cases = [("acoustic, all freq < 352.8k", np.ones_like(absnu), np.ones_like(absnu)),
                         ("bandlimited(fs/2) target, all freq", (absnu < fs / 2).astype(float), np.ones_like(absnu)),
                         ("acoustic, error weighted to 0-20k", np.ones_like(absnu), (absnu <= 20000).astype(float)),
                         ("acoustic, error weighted to 0-24.1k", np.ones_like(absnu), (absnu <= 24100).astype(float))]
                hdr = f"{'design':36s}" + "".join(f"{c[0]:>38s}" for c in cases)
                print(hdr)
                floors = []
                rows = {}
                for cname, Tm, Wm in cases:
                    fl = np.zeros(NF)
                    res = {k: np.zeros(NF) for k in designs}
                    h2 = {k: 0.0 for k in designs}
                    for i in range(NF):
                        D = np.zeros((K, K + 1))
                        D[np.arange(K), np.arange(K)] = Tm[i] * Fk[i]
                        c = np.concatenate([A[i] * Fk[i], [np.sqrt(N0)]])
                        WD = Wm[i][:, None] * D
                        u = c / np.linalg.norm(c)
                        P = np.eye(K + 1) - np.outer(u, u)
                        fl[i] = np.linalg.norm(WD @ P, 2)
                        for name, G in designs.items():
                            E = WD - np.outer(Wm[i] * G[i], c)
                            res[name][i] = np.linalg.norm(E, 2)
                            h2[name] += np.sum(E ** 2) * (fs / 2 / NF) * 2   # x2: the conjugate families
                    floors.append(fl)
                    for name in designs:
                        rows.setdefault(name, []).append((20 * np.log10(res[name].max() / Fpeak),
                                                           fbase[res[name].argmax()],
                                                           10 * np.log10(h2[name] / 0.5)))
                    rows.setdefault("Parrott floor (H-inf optimum)", []).append(
                        (20 * np.log10(fl.max() / Fpeak), fbase[fl.argmax()], float("nan")))
                    # check: Wiener attains the floor at every f (only meaningful when the target is matched)
                    gap = np.max(np.abs(res["Wiener, true ADC model"] - fl) / np.maximum(fl, 1e-300))
                    rows.setdefault("  [check] max rel. gap Wiener-floor", []).append((gap, 0.0, float("nan")))
                for name, vals in rows.items():
                    if name.startswith("  [check]"):
                        print(f"{name:36s}" + "".join(f"{v[0]:>38.2e}" for v in vals))
                    else:
                        print(f"{name:36s}" + "".join(
                            f"{v[0]:>13.1f} dB @{v[1]/1e3:6.2f}k {('H2 %6.1f dBFS' % v[2]) if v[2]==v[2] else '':>14s}"
                            for v in vals))
                # frequency-resolved worst-case profile for the acoustic, 0-24.1k-weighted case
                if bits == 16:
                    cname, Tm, Wm = cases[3]
                    print(f"   profile sigma_max(E(f)) dB re F(0), case '{cname}':")
                    for fr in [5000, 15000, 19000, 20000, 20500, 21000, 21500, 22000]:
                        i = int(np.argmin(np.abs(fbase - fr)))
                        D = np.zeros((K, K + 1))
                        D[np.arange(K), np.arange(K)] = Tm[i] * Fk[i]
                        c = np.concatenate([A[i] * Fk[i], [np.sqrt(N0)]])
                        WD = Wm[i][:, None] * D
                        u = c / np.linalg.norm(c)
                        fl = np.linalg.norm(WD @ (np.eye(K + 1) - np.outer(u, u)), 2)
                        vals = [np.linalg.norm(WD - np.outer(Wm[i] * G[i], c), 2) for G in designs.values()]
                        print(f"     f={fbase[i]:8.0f}  floor {20*np.log10(fl/Fpeak):7.1f}  " +
                              "  ".join(f"{lab} {20*np.log10(v/Fpeak):7.1f}" for lab, v in zip(["LPF22.05","LPF21.025","LPF20","WienerTrue","WienerYY"], vals)))


if __name__ == "__main__":
    main()
