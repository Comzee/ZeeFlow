# SPDX-License-Identifier: MIT
"""exp9_transition_density.py - transition density of 1-bit loops and the white-jitter estimate (computed here).
In-band error power for white edge jitter sigma_t on a plain 1-bit (NRZ) output: 8 * rho * B * fs * sigma_t^2
(Risbo 1994 via Magrath 1996 App. E.2.1: error variance = sigma_t^2 var(y[k]-y[k-1]) / T^2, var = 4 rho).
Prints rho per rate/order/level and the resulting SNR re 0 dB SACD (power 0.125) for 10 ps, 1 ps, 100 fs."""
import sys; sys.path.insert(0, ".")
from sdmlib import *
import numpy as np
for rate in ("DSD64","DSD256","DSD1024"):
    fs=DSD[rate]
    for n,H in ((5,1.5),(7,1.5)):
        z,p,fc=butter_for_hinf(n,H,fs,opt_zero_freqs(n,20000.0))
        for A in (0.0,0.25,0.5):
            u,f0=sine(1<<20,fs,1000.0,A)
            y,bad,st=run_sdm(to_sos(z,p),u+1e-6,vlim=100.0)
            print(rate,n,H,A,"transition density %.3f"%np.mean(y[1:]!=y[:-1]))
for rate in ("DSD64", "DSD256", "DSD1024"):
    fs = DSD[rate]
    for sj in (10e-12, 1e-12, 100e-15):
        print(rate, f"sigma_t {sj*1e12:g} ps: SNR {10*np.log10(0.125/(8*0.73*20000.0*fs*sj**2)):.1f} dB")
