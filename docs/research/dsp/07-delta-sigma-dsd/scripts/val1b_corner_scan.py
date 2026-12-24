# SPDX-License-Identifier: MIT
"""val1b_corner_scan.py - 5th-order Butterworth-pole NTFs, zeros at DC or DC+12k+20k (Janssen SDM1/SDM2 style),
corner 80..140 kHz at DSD64: Hinf, simulated SNR and THD for a 1 kHz sine at amplitude 0.5 (computed here)."""

import numpy as np
from sdmlib import *
fs=DSD['DSD64']; N=1<<20
u,f0=sine(N,fs,1000.,0.5)
for zf in [None,[0,11.9e3,20.1e3]]:
  for fc in [80e3,90e3,100e3,110e3,120e3,140e3]:
    z,p=ntf_butter(5,fc,fs,zf); sos=to_sos(z,p)
    y,bad,st=run_sdm(sos,u); m=measure(y,fs,f0)
    print('res' if zf else 'dc ',int(fc/1e3),'Hinf',round(hinf(z,p,fs),3),'SNR',round(m['snr'],1),'THD',round(m['thd_db'],1),'bad',bad)
