# SPDX-License-Identifier: MIT
"""Writes the test files of experiment-plan.md. Usage: make_signals.py <outdir> [short]. 24-bit, TPDF dither, 44.1k, sent through the
normal chain, and 176.4k raw codes for an output that passes them unchanged. The host's loader takes FLAC at 44.1 to 192 kHz;
with ffmpeg present every file is also written as FLAC and read back. True peak (8x, first 3 s, left) printed: it must stay
below 0 dBFS so that the limiter never acts."""
import sys,wave,os,shutil,subprocess
import numpy as np
out=sys.argv[1]; sec=4 if len(sys.argv)>2 else 30; os.makedirs(out,exist_ok=True); rng=np.random.default_rng(16)
def put(name,x,fs,dither=True):
    q=2.0**23; v=x*q+(rng.random(x.shape)-rng.random(x.shape) if dither else 0); i=np.clip(np.round(v),-2**23,2**23-1).astype('<i4')
    if i.ndim==1: i=np.repeat(i[:,None],2,1)
    b=np.ascontiguousarray(i).reshape(-1).view(np.uint8).reshape(-1,4)[:,:3].tobytes()
    with wave.open(os.path.join(out,name+'.wav'),'wb') as w: w.setnchannels(2); w.setsampwidth(3); w.setframerate(fs); w.writeframes(b)
    if shutil.which('ffmpeg'):
        a=os.path.join(out,name); subprocess.run(['ffmpeg','-v','error','-y','-i',a+'.wav','-c:a','flac','-sample_fmt','s32','-bits_per_raw_sample','24',a+'.flac'],check=True)
        back=subprocess.run(['ffmpeg','-v','error','-i',a+'.flac','-f','s24le','-'],check=True,capture_output=True).stdout; assert back==b,'FLAC differs: '+name
    c=x[:1<<17] if x.ndim==1 else x[:1<<17,0]; X=np.fft.rfft(c-0.); tp=np.max(np.abs(np.fft.irfft(np.r_[X,np.zeros(7*(c.size//2))],8*c.size)))*8 if c.size%2==0 else np.nan
    print("%-28s %7d Hz %6.1f s peak %7.2f, true peak %7.2f dBFS crest %5.2f dB"%(name,fs,x.shape[0]/fs,20*np.log10(np.max(abs(i))/q+1e-12),20*np.log10(tp+1e-12),20*np.log10(np.max(abs(x))/(np.std(x)+1e-30)+1e-30)))
fs=44100; N=1<<17; n=np.arange(sec*fs)
co=lambda f:(2*round(f*N/fs/2)+1)*fs/N        # odd bin of a 2^17 block: every code is visited, period 2.97 s
s=lambda f,db,ph=0.: 10**(db/20)*np.sin(2*np.pi*co(f)*n/fs+ph)
put('01-silence',0*n*1.,fs)
for L in (-1,-10,-20,-60,-90,-120): put('02-tone-997Hz%+ddBFS'%L,s(997,L),fs)
put('03-tone-10kHz-3dBFS',s(10000,-3),fs)
put('04-twin-19k-20k-7dBFS',s(19000,-7.05)+s(20000,-7.05),fs)
put('05-smpte-60-7k',s(60,-3.05)+s(7000,-15.09),fs)
fr=np.geomspace(20,20000,32); b=np.array([co(f) for f in fr]); best=None
for t in range(200):
    ph=rng.random(32)*2*np.pi; m=np.arange(1<<15)*4; y=np.sin(2*np.pi*b*m[:,None]/fs+ph).sum(1); c=np.max(abs(y))
    if best is None or c<best[0]: best=(c,ph)
y=np.zeros(n.size)
for f,p in zip(b,best[1]): y+=np.sin(2*np.pi*f*n/fs+p)
put('06-multitone32',y/np.max(abs(y))*10**(-1.1/20),fs)
j=np.array([-.5,-.5,.5,.5]); jt=np.tile(j,n.size//4+1)[:n.size]+-((n//96)%2)*2.0**-23
put('07-jtest-44k1',jt,fs,False)
R=np.log(20000/20); T=(round(20*sec/R)/20)*R; t=np.arange(int(T*fs))/fs; Ls=T/R; sw=np.sin(2*np.pi*20*Ls*np.exp(t/Ls)); k=441; sw[:k]*=np.linspace(0,1,k); sw[-k:]*=np.linspace(1,0,k)
put('08-sync-sweep-20-20k',np.r_[sw*10**(-3/20),np.zeros(fs)],fs)
z=rng.normal(size=1<<20 if sec>4 else 1<<17); Z=np.fft.rfft(z); F=np.fft.rfftfreq(z.size,1/fs); Z[(F<20)|(F>20000)]=0; z=np.fft.irfft(Z,z.size); z/=np.max(abs(z)); t=np.arange(z.size)
put('09-noise-on-37Hz-a',.93*(.45*z+.55*np.sin(2*np.pi*37*t/fs)),fs); put('10-noise-on-37Hz-b',.93*(.45*z[::-1]+.55*np.cos(2*np.pi*37*t/fs)),fs)     # A5: fit on a, judge on 02 at -1 dBFS and on b
Z=np.fft.rfft(rng.normal(size=t.size)); F=np.fft.rfftfreq(t.size,1/fs); Z[(F<20)|(F>2000)]=0; z=np.fft.irfft(Z,t.size); z/=np.max(abs(z)); put('12-noise-2k-on-37Hz',.93*(.45*z+.55*np.sin(2*np.pi*37*t/fs)),fs)     # A5: the frequency-flat part
m=np.arange(fs*max(sec,20)); d=np.stack([rng.integers(-2**23,2**23,m.size),rng.integers(-2**23,2**23,m.size)],1)*10**(-14/20)/2.0**23; d[5*fs:7*fs]=0; d[6*fs]=(10**(-1/20),-10**(-1/20)); put('11-words-all-bits-stereo',d,fs,False)     # D1
f2=176400; M=np.arange(min(sec,8)*f2); put('20-raw-step-25Hz-176k4',np.where((M//(f2//50))%2,0.25,-0.25),f2,False)
# self-check of the coherent tone and the twin tone
x=np.fromfile(os.path.join(out,'04-twin-19k-20k-7dBFS.wav'),np.uint8)[44:].reshape(-1,6)[:N if sec>3 else None,:3]
v=((x[:,0].astype(np.int64)|x[:,1].astype(np.int64)<<8|x[:,2].astype(np.int64)<<16)^0x800000)-0x800000
S=np.abs(np.fft.rfft(v/2.0**23))/(N/2); hi=np.argsort(S)[-2:]; S2=S.copy(); S2[hi]=0
print("check 04: tones at %s Hz, %s dBFS; highest other bin %.1f dBFS"%(np.sort(hi*fs/N).round(2),np.round(20*np.log10(S[hi]),2),20*np.log10(S2.max())))
