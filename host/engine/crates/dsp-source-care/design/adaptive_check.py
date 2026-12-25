# SPDX-License-Identifier: MIT
"""End-to-end measurement. From host/engine build the source_care release
example; run with OPENBLAS_NUM_THREADS=1. No recordings or listening tests.
"""
import argparse
from pathlib import Path
import numpy as np
from scipy import signal
import corpus as c
import run

OLD = 'declip'
NEW = 'declip-adaptive'

def probes(seed, rate=44100):
    # Existing synthetic fixtures. No recordings.
    for k in c.KINDS:
        x = c.source(k, seed, seconds=4.25)
        x = signal.resample_poly(x, rate, c.HI, window=('kaiser', 9))
        yield k, x/abs(x).max()
    rng = np.random.default_rng(seed)
    for kind in ['impact','rattle','thump','burst','partials','dense']:
        n = rate * 2
        t = np.arange(n)/rate
        a = t % .375
        z = rng.standard_normal(n)
        band = lambda hz: signal.sosfilt(signal.butter(3, min(.94,2*hz/rate), output='sos'), z)
        env = lambda attack, decay: np.minimum(1,a/attack)*np.exp(-a/decay)
        modes = lambda f: np.sum([np.sin(t*2*np.pi*i + rng.uniform(0,6.28)) for i in f],axis=0)
        if kind=='thump':
            x = np.sin(2*np.pi*(52*a + 2.9*(1-np.exp(-a/.023))))*env(.0004,.1) + .12*band(6000)*env(.0003,.004)
        if kind=='impact':
            x = (band(4900)+.22*modes([148,233,311]))*env(.0005,.033)
        if kind=='rattle':
            x = (band(10400)+.45*modes([218,417]))*env(.0003,.047)
        if kind=='burst':
            x = band(16800)*env(.001,.018)
        if kind=='partials':
            x = modes(rng.uniform(210,2600,9))*env(.02,.24)
        if kind=='dense':
            x = modes([183, 218, 365])+.017*band(8700)
        yield kind, x/abs(x).max()

def clean_probes(seed, rate):
    t = np.arange(rate * 2) / rate
    rng = np.random.default_rng(seed)
    sine = lambda f: np.sin(2*np.pi*f*t)
    a = sine(997.31)
    b = sine(151.3) + 0.32*sine(298.5) + 0.45*sine(367.2)
    z = rng.standard_normal(len(t))
    yield 'silence', 0*t
    yield 'DC', np.full(len(a), .5)
    yield 'sine', a
    yield 'sweep', signal.chirp(t, 20, 2, .489*rate)
    yield 'sine16', c.dither16(a*.9998)
    yield 'square', np.sign(a)
    yield 'pulse', signal.square(2*np.pi*327.2*t, duty=.13)
    yield 'saw', signal.sawtooth(2*np.pi*131.3*t)
    yield 'triangle', signal.sawtooth(2*np.pi*450*t, width=.5)
    yield 'flat_synth', (signal.sawtooth(2*np.pi*375*t, width=.5)*1.18).clip(-1,1)
    yield 'fuzz', np.tanh(3*b)
    yield 'drive', np.tanh(1.3*b)
    yield 'overdrive', np.tanh(7*b)
    yield 'fuzz_cab', signal.sosfilt(signal.butter(4, 9000/rate, output='sos'), np.tanh(6*b))
    yield 'rail_synth', np.clip(1.8*b,-1,1)
    yield 'hold', np.repeat(z[::6],6)[:len(t)]
    yield 'white', z
    yield 'brown', np.cumsum(z)
    yield 'steps8', np.round(b*64)/64
    yield 'impulses', (np.arange(len(t))%617==0)*1.
    yield 'alternating', (-1.)**np.arange(len(t))
    yield 'near_max', .995*a + .001*z
    yield 'beats', sine(997.8)+a
    yield 'low', sine(39.97)
    yield 'quiet', .004*b
    yield 'clatter', signal.sosfilt(signal.butter(3,.46,output='sos'), z)

def through(name, y, fs):
    return run.through([name], y, fs)

def clean(items, rate):
    counts = np.zeros(3, int)
    for num, (kind,x) in enumerate(items,1):
        v = x / max(1.0, abs(x).max())
        hits = [(through(name, v, rate).view('u8') != v.view('u8')).sum() for name in [OLD,NEW]]
        # A sample at full scale cannot get any taller. Also check with
        # 6 dB of available room to expose false alarms on intentional rails.
        trimmed = through(NEW+'-half', v, rate)
        hits.append((trimmed.view('u8') != (0.5*v).view('u8')).sum())
        counts += np.array(hits)>0
        print('clean', rate, kind, *hits, flush=True)
    print('changed tracks (old, adaptive, beyond trim) / total', *counts, '/', num)

def db(power):
    return 10*np.log10(np.maximum(1e-30,power))

class Meter:
    """Hann power with equal sums of squared window weights. Local signal
    and error in Bark bands. A screening model, not a listening result.
    """
    def __init__(self, x, fs):
        self.n = n = 2**round(np.log2(fs*.032))
        self.w = np.hanning(n+1)[:-1]
        self.f = f = np.fft.rfftfreq(n,1/fs)
        self.bands = []
        for lo,hi in [(20,20000),(100,10000)]:
            self.bands.append((f>=lo)&(f<=hi))
        bark = 13*np.arctan(.00076*f)+3.5*np.arctan((f/7500)**2)
        self.bank = (np.arange(25)[:,None]==np.floor(bark)) & self.bands[0]
        self.bank = self.bank[self.bank.any(axis=1)].astype(float)
        khz = np.maximum(.02, f/1000)
        ath = 3.64*khz**-.8-6.5*np.exp(-.6*(khz-3.3)**2)+.001*khz**4
        quiet = (np.where(self.bank,ath,np.inf)).min(axis=1)
        self.power_ref = self.power(x)
        # 1 RMS = 96 dB SPL. Conservative 20 dB masking offset. Simple
        # triangular spreading in dB, upwards shallower than downwards.
        b = np.arange(len(quiet))
        d = b[:,None]-b[None,:]
        spread = 10.**((-20-np.where(d>0,16*d,-26*d))/10)
        self.threshold = (self.power_ref @ self.bank.T) @ spread.T + 10**((quiet-96)/10)

    def power(self,x):
        n = self.n
        y = np.pad(x,(n,n))
        a = np.lib.stride_tricks.sliding_window_view(y,n)[::n//4]
        p = abs(np.fft.rfft(a*self.w))**2*(2/(n*(self.w@self.w)))
        p[:,[0,-1]] *= .5
        return p

    def read(self,e):
        p = self.power(e)
        bands = [db(p[:,m].sum() / self.power_ref[:,m].sum()) for m in self.bands]
        above = (p @ self.bank.T)/self.threshold
        return *bands, db(above.max()), (above>1).sum()

def trial(kind, u, y, mask, rate, strict):
    meter = Meter(u, rate)
    results = []
    for name in [None,OLD,NEW]:
        z = y if name is None else through(name,y,rate)
        diff = z - u
        changes = z.view('u8')!=y.view('u8')
        wrong = np.sum(changes & ~mask)
        if name == NEW:
            assert np.all(np.abs(z)<=1) and np.all(np.abs(z)>=np.abs(y))
            assert np.array_equal(np.signbit(y),np.signbit(z))
            if strict: assert not wrong, (kind, wrong)
        cut = db((diff[mask]**2).sum()/(u[mask]**2).sum())
        sample = abs(z).max()
        true = abs(signal.resample_poly(z, 4, 1, window=('kaiser',10))).max()
        results.append([cut,*meter.read(diff),wrong,db((sample/abs(y).max())**2),db(true**2)])
    return np.array(results)

def cases(probe, drive, fault):
    # Same explicit room in both versions. Fit does not get any of these parameters.
    ceiling = .48
    u = probe*10**(drive/20)
    y = u.clip(-1,1)
    mask = abs(u)>1
    if fault.startswith('soft'):
        k = float(fault[4:]) if len(fault)>4 else .62
        mask = abs(u)>k
        y = c.softclip(probe,drive,knee=k,ceiling=1.)
    if fault=='filtered':
        taps = signal.firwin(27,.78)
        u,y = (signal.fftconvolve(v,taps,'same') for v in (u,y))
    if fault=='smooth':
        u,y = (np.convolve(v,[.25,.5,.25],'same') for v in (u,y))
    if fault=='dither':
        y = c.dither16(y*ceiling)/ceiling
    return u*ceiling, y*ceiling, mask

def compare(items, fs, faults):
    table = {}
    for k, probe in items:
        print(k, flush=True)
        for fault in faults:
            for drive in [1,3,6]:
                case = fault,drive
                u,y,m = cases(probe, drive, fault)
                a = trial((k,*case),u,y,m,fs,fault=='hard' or fault.startswith('soft'))
                table.setdefault(case,[]).append(a)
                print(' ',*case,m.sum(),*[' '.join('%6.2f'%v for v in row) for row in a.T[[0,2,3,5]]],flush=True)
    print('Per case means in dB, triples = untreated / declip / adaptive')
    print('fault drive cut | 20-20k | 100-10k | max above mask | exposed cells (sum) | others changed | peak rise (max) | dBTP (max)')
    for case, rows in table.items():
        r = np.array(rows)
        avg = r.mean(axis=0)
        avg[:,4:6]=r[:,:,4:6].sum(axis=0)
        avg[:,6:]=r[:,:,6:].max(axis=0)
        print(*case, ' | '.join(' '.join('%.2f'%v for v in row) for row in avg.T))
        print('wins/ties/losses vs declip (cut, mid, max over mask), largest losses in dB')
        delta = r[:,2,:]-r[:,1,:]
        for axis in [0,2,3]:
            d = delta[:,axis]
            print((d<-.01).sum(),(abs(d)<=.01).sum(),(d>.01).sum(),round(d.max(),2), end=' / ')
        print()

def ruler(fs):
    v = np.sin(np.arange(fs)*2*np.pi*1000/fs)*.5
    m = Meter(v,fs)
    got = m.power_ref.sum()/4*(m.n/len(v))
    assert abs(got-.125)<1e-12 and abs(m.read(.01*v)[0]+40)<1e-10
    print('1 kHz, 0.5 peak, power read/expected',got,.125)
    print('1 percent error, expected -40',m.read(.01*v))
    print('identity floor',m.read(v-v))
    print('0.01 error by subtraction, residual dB',db(np.mean(((v+.01*v)-v-.01*v)**2)))
    from scipy.special import ndtr
    for a in [1.,2.,3.,4.]:
        L = np.exp(-a*a/2)/np.sqrt(2*np.pi)/ndtr(-a)
        var = 1+a*L-L*L
        print('Gaussian, threshold in sigma, ideal gain, tail approximation gain',a,
              db(1+(L-a)**2/var),db((var+(L-a)**2)/(var+(L-a-1/(1.26+a))**2)))

if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('study',choices=['clean','compare','ruler'])
    p.add_argument('--seed',type=int,default=93)
    p.add_argument('--rate',type=int,default=44100)
    p.add_argument('--faults',default='hard,soft')
    p.add_argument('--cache', type=Path, help='optional scratch directory for the deterministic fixtures')
    args = p.parse_args()
    def corpus():
        if not args.cache:
            return probes(args.seed,args.rate)
        args.cache.mkdir(exist_ok=True,parents=True)
        path = args.cache / f'probes{args.rate}_{args.seed}.npz'
        if not path.exists():
            np.savez(path,**dict(probes(args.seed,args.rate)))
        return np.load(path).items()

    if args.study=='ruler':
        ruler(args.rate)
    elif args.study=='clean':
        from itertools import chain
        clean(chain(clean_probes(args.seed,args.rate),corpus()),args.rate)
    else:
        compare(corpus(),args.rate,args.faults.split(','))
