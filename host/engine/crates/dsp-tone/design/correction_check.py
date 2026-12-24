#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""An invented converter (sinc droop of a 48 kHz hold, second-order filter at 45 kHz, coupling capacitor at 3 Hz, a
resonance of +1.5 dB at 7 kHz) is "measured" as text, the program makes a filter from it, and the product of both is
computed here independently. Then the same filter runs on noise through `tone output` and is compared with a direct
convolution. Needs `cargo build --release -p dsp-tone --example tone`."""
import numpy as np, subprocess, os, tempfile
BIN=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../target/release/examples/tone')
_dir=tempfile.TemporaryDirectory(dir=os.path.dirname(os.path.abspath(__file__))); T=_dir.name
def dac(f):
    s=1j*f; A=10**(1.5/40); r=s/7000
    return np.sinc(f/48000)/((s/45000)**2+1.2*s/45000+1)*(s/3)/(s/3+1)*(r*r+A*r/3+1)/(r*r+r/3/A+1)
def tool(*a): return subprocess.run([BIN,*map(str,a)],capture_output=True,text=True,check=True).stdout.strip()
f=np.geomspace(5,23000,1500); h=dac(f)
np.savetxt(T+'/m.txt',np.c_[f,20*np.log10(abs(h)),np.degrees(np.angle(h))],fmt='%.6g',header='Freq dB degrees')
F=np.geomspace(25,19000,400); lvl=lambda x:20*np.log10(abs(x)); at1k=lambda y:y-np.interp(1000,F,y)
print('uncorrected: %.2f dB from flat (25 Hz - 19 kHz, level at 1 kHz = 0)'%max(abs(at1k(lvl(dac(F))))))
for opts in ('smooth=0.02','smooth=1/12' ,'smooth=0.33','smooth=0.02 phase=linear','smooth=0.02 phase=linear prering=1ms','smooth=0.02 phase=measured','smooth=0.02 strength=0.5'):
    opts=opts.replace('1/12','0.0833')
    open(T+'/s.txt','w').write(f'correct out0 "m.txt" {opts}\n')
    for fs in (48000,768000):
        said=tool('fix',T+'/s.txt',fs,T+'/h.f64'); h=np.fromfile(T+'/h.f64'); lead=int(said.split(' taps, ')[1].split()[0])
        n=1<<20; k=np.round(F/fs*n).astype(int); fk=k*fs/n                       # nearest bins of a long transform
        H=np.fft.rfft(h,n)[k]*np.exp(2j*np.pi*k/n*lead); C=dac(fk)*H; left=max(abs(at1k(lvl(C))))
        ph=np.unwrap(np.angle(C)); m=F>100; line=np.polyval(np.polyfit(fk[m],ph[m],1),fk[m]); bend=np.degrees(max(abs(ph[m]-line)))
        print(f'{opts:38s} {fs:6d} Hz: {len(h):6d} taps, {lead:6d} early, {left:7.4f} dB from flat, phase within {bend:5.2f} deg of a pure delay above 100 Hz')
open(T+'/s.txt','a').write('options trim=off\n')   # else the stream is turned down by the highest gain, the saved filter is not
rng=np.random.default_rng(1); x=rng.standard_normal((60000,1))*.1; x.tofile(T+'/x.f64')
said=tool('output',T+'/s.txt',48000,T+'/x.f64',T+'/y.f64','out=1','block=777'); y=np.fromfile(T+'/y.f64')
tool('fix',T+'/s.txt',48000,T+'/h.f64'); h=np.fromfile(T+'/h.f64'); n=1<<17
want=np.fft.irfft(np.fft.rfft(x[:,0],n)*np.fft.rfft(h,n),n)[:len(y)]
print('stream against FFT convolution in numpy: %.1f dB of the signal'%(20*np.log10(np.std(y-want[:len(y)])/np.std(want))))
