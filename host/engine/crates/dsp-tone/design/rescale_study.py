#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Moves impulse responses between rates with the Rust routine and compares spectra with the original's, computed here
independently. Also prints how far the result rings. Needs `cargo build --release -p dsp-tone --example tone`."""
import numpy as np, subprocess, os, tempfile, struct
BIN=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../../target/release/examples/tone'); _dir=tempfile.TemporaryDirectory(dir=os.path.dirname(os.path.abspath(__file__))); T=_dir.name
def wav(path,x,fs):
    d=np.asarray(x,'<f8').tobytes()
    open(path,'wb').write(b'RIFF'+struct.pack('<I',36+len(d))+b'WAVEfmt '+struct.pack('<IHHIIHH',16,3,1,fs,fs*8,8,64)+b'data'+struct.pack('<I',len(d))+d)
def move(x,fs,to,expand):
    wav(T+'/a.wav',x,fs); r=subprocess.run([BIN,'ir',T+'/a.wav',f'rate={to}',f'expand={"yes" if expand else "no"}',f'save={T}/b.f64'],capture_output=True,text=True,check=True).stdout
    return np.fromfile(T+'/b.f64'),int(r.split(' taps, ')[1].split()[0]),r.strip()
def H(x,lead,fs,f):
    n=np.arange(len(x))-lead; return np.array([np.dot(x,np.exp(-2j*np.pi*v/fs*n)) for v in f])
def eq(fs,text):
    open(T+'/s.txt','w').write('options fir=minimum\npipe in0 > '+text+' > out0\n'); r=subprocess.run([BIN,'fir',T+'/s.txt',str(fs),T+'/c.f64'],capture_output=True,text=True,check=True); return np.fromfile(T+'/c.f64')
rng=np.random.default_rng(3); t=np.arange(12000)
room=rng.standard_normal(12000)*np.exp(-t/1500)*.05; room[37]+=1
pulse=np.zeros(400); pulse[133]=1
EQ='lshelf f=100 q=0.7 g=5 > peak f=3000 q=2 g=-6 > hshelf f=9000 q=0.7 g=4'
cases=[('unit pulse',np.array([1.]),44100),('pulse at 133',pulse,352800),('EQ made at 44.1k',eq(44100,EQ),44100),('EQ made at 352.8k',eq(352800,EQ),352800),('noisy room, 48k',room,48000)]
db=lambda x:20*np.log10(np.abs(x)+1e-300)
print('case, from -> to, expand | largest |H - H0| in dB re peak up to 0.93 of the lower band edge | gain just below/above the old band edge, dB | taps, lead, -100 dB extent')
for name,x,fs in cases:
    for to in (44100,48000,96000,352800,768000,2822400):
        if to==fs or (to>1e6 and len(x)>2000): continue
        for ex in ((True,False) if to>fs else (False,)):
            h,lead,_=move(x,fs,to,ex); ny=min(fs,to)/2; f=np.linspace(20,.93*ny,160); a=H(x,0,fs,f); b=H(h,lead,to,f)
            e=db(np.max(abs(a-b))/np.max(abs(a))); hi=np.array([.97*ny,1.0*ny,min(1.03*ny,to/2),min(1.5*ny,to/2)]); g=db(H(h,lead,to,hi))
            big=np.nonzero(abs(h)>1e-5*abs(h).max())[0]
            print(f'{name:18s} {fs:7d} -> {to:7d} {"expand" if ex else "      "} {e:8.1f} dB   {np.round(g,2)}   {len(h):7d} {lead:5d}   {big[0]-lead:6d} .. {big[-1]-lead}')
