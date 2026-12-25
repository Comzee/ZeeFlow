# SPDX-License-Identifier: MIT
"""How good a stage for headphones is, in just noticeable differences. Shared by stage_bound.py, stage_fit.py and stage_compare.py.

Middle = (left + right)/2 passes untouched, side = (left - right)/2 goes through one filter H. A sound on the left alone then reaches
the near ear as (1+H)/2 and the far ear as (1-H)/2. So H alone decides level and time difference, the tone at the sides, and the room a
loud tone needs.
"""
import numpy as np, functools
import head
F = np.geomspace(60, 16000, 260)                                   # the design grid; checks use others
erb = lambda f: 24.7*(4.37e-3*f + 1)                               # Glasberg and Moore 1990
def weight(f): w = np.gradient(f)/erb(f); return w/w.sum()         # every auditory band counts the same

HEADS = [dict(radius=r, ear=e, metres=2.) for r in (.080, .0875, .095) for e in (90., 100.)]   # Kuhn's sphere, smaller and larger, ears a little back

@functools.lru_cache(None)
def _target(key):
    f = np.array(key); fine = np.geomspace(20, 20000, 500); ild = itd = env = 0
    for k in HEADS:
        r = head.ratio(fine, **k); ph = np.unwrap(np.angle(r)); gd = -np.gradient(ph, 2*np.pi*fine)
        ild = ild + np.interp(f, fine, -20*np.log10(abs(r))); itd = itd + np.interp(f, fine, -ph/2/np.pi/fine); env = env + np.interp(f, fine, gd)
    n = len(HEADS); return ild/n, itd/n, env/n
def target(f): return _target(tuple(f))

# Just noticeable difference of the time between the ears for tones: Klumpp and Eady 1956, from memory of the published curve; twice that, because
# it is worse away from the middle. Above 1.4 kHz the ear follows the envelope only, and coarsely.
def jnd_itd(f): return 2e-6*np.exp(np.interp(np.log(f), np.log([60, 90, 250, 500, 800, 1000, 1250, 1400, 1500]), np.log([110, 75, 28, 14, 11, 11, 24, 80, 1e4])))
JND_ENV = 200e-6; JND_ILD = 1.0; JND_TONE = 1.0

def cues(H, f):
    near, far = (1+H)/2, (1-H)/2; ph = np.angle(far/near)
    ild = 20*np.log10(np.maximum(abs(near), 1e-9)/np.maximum(abs(far), 1e-9))
    tone = [20*np.log10(abs(near)+abs(far)), 10*np.log10(abs(near)**2+abs(far)**2)]    # loudness adding as pressure, as power: hearing lies between
    return ild, ph, tone

def terms(H, f, w=None, tones=None):
    """Squared errors in JND at each frequency: level difference, time difference, envelope time, tone at the side."""
    w = weight(f) if w is None else w; ild, ph, tone = cues(H, f); I, T, E = target(f)
    want = -2*np.pi*f*T; dph = np.angle(np.exp(1j*(ph-want)))
    t = dph/2/np.pi/f/jnd_itd(f)
    gd = -np.gradient(np.unwrap(ph), 2*np.pi*f); e = np.where(f > 1500, (gd-E)/JND_ENV, 0)
    mean = [np.sum(w*x) for x in tone] if tones is None else tones
    c = np.sqrt(sum((x-m)**2 for x, m in zip(tone, mean))/2)/JND_TONE
    return ((ild-I)/JND_ILD)**2, t**2, e**2, c**2

def reach(H): return 20*np.log10(np.max(abs(1+H)+abs(1-H))/2)

def bauer(f, hz=700., level=4.5):
    """The present kind, from the relations in crossfeed.rs. Gives near and far."""
    low_db = -5/6*level-3; low = 10**(low_db/20); cut = 1-10**((level/6-3)/20); cut_hz = hz*2**((low_db-20*np.log10(cut))/12); al = 1/(1-cut+low)
    s, c = 1j*f/cut_hz, 1j*f/hz; return al*(s+1-cut)/(s+1), al*low/(1+c)
def kept(f, hz=700., level=4.5):
    r = 10**(-level/20); c = r/(1+r)/(1+1j*f/hz); return 1-c, c
