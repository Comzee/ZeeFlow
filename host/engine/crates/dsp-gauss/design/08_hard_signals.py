# SPDX-License-Identifier: MIT
"""Study 8. Both forms that listen, on signals made to mislead them. Printed: the cut of `bell-clean-follow` every four seconds,
and what the survey of the whole file says. Rest is 0.88 of Nyquist below 50 kHz and 0.725 above.
Run: python3 -I 08_hard_signals.py
"""
import os, subprocess, tempfile
import numpy as np
from scipy import signal
BELL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../target/release/examples/bell")   # cargo build --release -p dsp-gauss --example bell
rng = np.random.default_rng(1); T = tempfile.mkdtemp() + '/'
def run(x,fs,label):
    x.astype('<f8').tofile(T+'x.f64')
    o=subprocess.run([BELL,'run','bell-clean-follow',str(fs),str(fs),'1',T+'x.f64',T+'y.f64'],capture_output=True,text=True).stdout.split('\n')
    cuts=[l.split()[3] for l in o if ' s  cut ' in l]
    s=subprocess.run([BELL,'survey',str(fs),T+'x.f64'],capture_output=True,text=True).stdout.strip()
    print(f'{label:46} follow {" ".join(cuts[::4])} | survey {s}')
def shaped(n,fs,slope):  # noise falling `slope` dB per Nyquist
    X=np.fft.rfft(rng.standard_normal(n)); f=np.linspace(0,1,len(X)); return np.fft.irfft(X*10**(slope*f/20))
n=44100*24
# folding or not: made at 88.2k, decimated
def dec(x,h): return np.convolve(x,h,'same')[::2]
leaky=signal.remez(65,[0,.23,.29,.5],[1,0],fs=1.0); sharp=signal.firwin(2001,.985*.25*2,window=('kaiser',12))
hb=signal.firwin(129,.5,window=('kaiser',8))
for sl in (-40,-70):
    m=shaped(2*n,1,2*sl)*.1
    run(dec(m,leaky),44100,f'music {sl} dB/Nyq, leaky ADC')
    run(dec(m,sharp),44100,f'music {sl} dB/Nyq, sharp ADC')
    run(dec(m,hb),44100,f'music {sl} dB/Nyq, half-band ADC')
    y=dec(m,sharp); q=2.**-15
    run(np.round(y/q+rng.random(n)-rng.random(n))*q,44100,f'  sharp, 16 bit TPDF')
    # shaped dither, 9-tap like: simple (1-z^-1)^... high-pass noise
    e=signal.lfilter([1,-2,1],1,rng.standard_normal(n))*q*.6
    run(y+e,44100,'  sharp, 16 bit noise-shaped')
    g=signal.firwin(801,16000/22050,window=('kaiser',10)); run(np.convolve(y,g,'same'),44100,'  lossy, cut at 16 kHz'); run(np.round((np.convolve(y,g,'same'))/q+rng.random(n)-rng.random(n))*q,44100,'  lossy, cut at 16 kHz, 16 bit')
    run(y*10**(-50/20),44100,'  very quiet (-50 dB)')
    z=y.copy(); z[:n//2]*=1e-9; run(z,44100,'  silence, then music')
    z=y.copy(); k=np.arange(n)/44100; run(z+1e-3*np.sin(2*np.pi*15734*k),44100,'  CRT whistle 15.7 kHz')
    c=np.zeros(n); c[::4410]=.9; run(c+y*1e-2,44100,'  clicks')
N=96000*24
m=shaped(N,1,-90)*.1+rng.standard_normal(N)*1e-6
run(m,96000,'96k music'); 
h=signal.lfilter(signal.firwin(301,.55,pass_zero=False),1,rng.standard_normal(N))*1e-4; run(m+h,96000,'96k with noise from 26 kHz')
k=np.arange(N)/96000; run(m+1e-3*np.sin(2*np.pi*30000*k),96000,'96k with a 30 kHz whistle')
run(shaped(N,1,-10)*.05,96000,'96k bright, nearly flat')
# broadband noise that rises towards Nyquist
hp=signal.firwin(301,.86,pass_zero=False)
for up in (10,20,30):
    m=shaped(n,1,-60)*.1; e=signal.lfilter(hp,1,rng.standard_normal(n)); level=np.sqrt(np.mean(signal.lfilter(signal.firwin(301,[.7,.8],pass_zero=False),1,m)**2))
    run(m+e/np.std(e)*level*10**(up/20),44100,f'top eighth filled with noise, {up} dB up')
