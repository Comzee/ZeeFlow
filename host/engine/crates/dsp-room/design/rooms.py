# SPDX-License-Identifier: MIT
"""Rooms to test a correction on: loudspeakers, a seat, and what a microphone would hear, for any place.

Three independent makers of the same thing, so that no result rests on one of them:
  Shoebox   rectangular room as a sum of its modes, each with the damping its walls give it
  images    the same rectangular room by mirror sources (a check of Shoebox, and full bandwidth)
  LRoom     an L-shaped room; the modes of its floor plan are computed on a grid, for nothing is known in closed form
Every maker returns transfer functions for a flat volume acceleration, times the loudspeaker's own response.
"""
import os
os.environ.setdefault("OMP_NUM_THREADS", "1")
import numpy as np

C = 343.0

def speaker(f, kind, f0, q=0.7):
    """Closed box: second-order high-pass. Bass reflex: fourth order, two equal pairs."""
    s = 1j*np.maximum(f, 1e-6)/f0
    one = s*s/(s*s+s/q+1)
    return one if kind == "closed" else s**4/((s*s+s/0.5412+1)*(s*s+s/1.3066+1))

class Shoebox:
    """Modes of a rectangular room. `beta`: real admittance of the six walls at 50 Hz, and the exponent with which it changes."""
    def __init__(self, size, beta, slope, top=900.0):
        self.size = np.asarray(size, float); self.beta = np.asarray(beta, float); self.slope = slope
        n = [np.arange(int(2*top*L/C)+1) for L in self.size]
        N = np.array(np.meshgrid(*n, indexing="ij")).reshape(3, -1).T
        fn = C/2*np.sqrt(((N/self.size)**2).sum(1))
        keep = fn <= top
        self.N, self.fn = N[keep], fn[keep]
        eps = np.where(self.N > 0, 2.0, 1.0)
        self.norm = eps.prod(1)
        b = self.beta.reshape(3, 2).sum(1)*(np.maximum(self.fn, 20)[:, None]/50)**slope
        self.delta = C/2*(eps*b/self.size).sum(1)            # 1/s; T60 = 6.91/delta
    def psi(self, r):
        return np.cos(np.pi*self.N*np.asarray(r)/self.size).prod(1)
    def response(self, f, src, places):
        """[place, frequency]"""
        w = np.maximum(2*np.pi*f, 1e-3); wn = 2*np.pi*self.fn          # at 0 Hz the lowest mode is a pressure that stays
        amp = np.array([self.psi(p) for p in places])*(self.norm*self.psi(src))
        near = self.fn < 1.15*f.max()+20
        self_delta = np.maximum(self.delta, 1e-3)
        out = np.zeros((len(places), len(f)), complex)
        j = np.nonzero(near)[0]
        for i in np.array_split(j, max(1, len(j)//400)):
            out += amp[:, i]@(1/(wn[i, None]**2-w**2+2j*w*self_delta[i, None]))
        # Modes far above the band change slowly inside it: a coarse grid and a spline.
        j = np.nonzero(~near)[0]
        if len(j):
            from scipy.interpolate import CubicSpline
            g = np.linspace(f.min(), f.max(), 41); wg = 2*np.pi*g
            far = sum(amp[:, i]@(1/(wn[i, None]**2-wg**2+2j*wg*self_delta[i, None])) for i in np.array_split(j, max(1, len(j)//2000)))
            out += CubicSpline(g, far, axis=1)(f)
        V = self.size.prod()
        return out*C*C/V*4*np.pi             # 1 at one metre in the open

def images(size, refl, src, places, fs, seconds, top=None):
    """Mirror sources with one reflection factor per wall (six), sampled at fs with a windowed sinc of 32 taps."""
    size = np.asarray(size, float); refl = np.asarray(refl, float).reshape(3, 2)
    n = int(seconds*fs); R = seconds*C
    m = [np.arange(-int(R/(2*L))-1, int(R/(2*L))+2) for L in size]
    out = np.zeros((len(places), n+64))
    axis = []
    for a in range(3):
        for q in (0, 1):
            pos = (1-2*q)*src[a]+2*m[a]*size[a]
            g = refl[a, 0]**np.abs(m[a]-q)*refl[a, 1]**np.abs(m[a])
            axis.append((pos, g))
    X = np.concatenate([axis[0][0], axis[1][0]]), np.concatenate([axis[0][1], axis[1][1]])
    Y = np.concatenate([axis[2][0], axis[3][0]]), np.concatenate([axis[2][1], axis[3][1]])
    Z = np.concatenate([axis[4][0], axis[5][0]]), np.concatenate([axis[4][1], axis[5][1]])
    k = np.arange(-16, 16)
    for ip, p in enumerate(places):
        dxy = (X[0][:, None]-p[0])**2+(Y[0][None]-p[1])**2; gxy = X[1][:, None]*Y[1][None]
        ok = dxy < R*R
        dxy, gxy = dxy[ok], gxy[ok]
        for z, gz in zip(*Z):
            d = np.sqrt(dxy+(z-p[2])**2); s = d < R
            t = d[s]/C*fs; a = gxy[s]*gz/np.maximum(d[s], .05)
            i = np.floor(t).astype(int); fr = t-i
            for kk in k:
                x = kk-fr
                np.add.at(out[ip], i+kk+16, a*np.sinc(x)*np.cos(np.pi*x/33)**2)
    return out[:, 16:16+n]

class LRoom(Shoebox):
    """An L-shaped room. Its floor plan has no closed form: the plan's modes come from a grid, the height adds its cosines."""
    def __init__(self, size, cut, beta, slope, h=0.14, top=900.0):
        n = [max(4, int(round(L/h))) for L in size[:2]]; self.h = np.array(size[:2])/n
        I = np.indices(n).reshape(2, -1).T; mid = (I+.5)*self.h
        inside = ~((mid[:, 0] > size[0]-cut[0]) & (mid[:, 1] > size[1]-cut[1]))
        idx = np.full(n, -1); idx.reshape(-1)[inside] = np.arange(inside.sum())
        A = np.zeros((inside.sum(),)*2); wall = np.zeros(inside.sum())
        for a in range(2):
            for d in (-1, 1):
                J = I[inside].copy(); J[:, a] += d
                ok = (J[:, a] >= 0) & (J[:, a] < n[a]); nb = np.where(ok, idx[tuple(np.clip(J, 0, np.array(n)-1).T)], -1)
                r = np.nonzero(nb >= 0)[0]
                A[r, nb[r]] -= 1/self.h[a]**2; A[r, r] += 1/self.h[a]**2; wall[nb < 0] += 1/self.h[a]
        lam, vec = np.linalg.eigh(A); lam = np.maximum(lam, 0)
        # A cosine on a grid of step h has the eigenvalue (2/h sin(kh/2))^2: undo that, on average over the directions.
        k = np.sqrt(lam); k = k*(1+(k*self.h.mean())**2/32)
        ok = C*k/2/np.pi < top; k, vec = k[ok], vec[:, ok]/np.sqrt(self.h.prod())
        share = (vec**2*wall[:, None]).sum(0)*self.h.prod()
        nz = np.arange(int(2*top*size[2]/C)+1); K, Z = (x.ravel() for x in np.meshgrid(np.arange(len(k)), nz, indexing="ij"))
        fn = C/2/np.pi*np.sqrt(k[K]**2+(np.pi*Z/size[2])**2); keep = fn < top; K, Z, fn = K[keep], Z[keep], fn[keep]
        self.K, self.Z, self.fn, self.vec, self.mid, self.size = K, Z, fn, vec, mid[inside], np.array(size)
        eps = np.where(Z > 0, 2.0, 1.0); self.norm = eps*size[2]
        self.delta = C/2*(share[K]*np.mean(beta[:4])+eps*np.sum(beta[4:])/size[2])*(np.maximum(fn, 20)/50)**slope
        self.volume_factor = self.size.prod()        # `response` divides by the volume of the box; the norms here are per volume
        self.norm = eps/size[2]*self.volume_factor
    def psi(self, r):
        w = np.clip(1-np.abs(self.mid-np.asarray(r)[:2])/self.h, 0, None).prod(1); i = np.nonzero(w)[0]
        return ((w[i]@self.vec[i])/w[i].sum())[self.K]*np.cos(np.pi*self.Z*r[2]/self.size[2])

F = np.arange(0, 500.0, 0.25)                 # four seconds long
FS = 1000.0

def scene(seed, kind="shoebox", measured=6, spread=0.25, grid=(0.3, 0.3, 0.15), noise=True):
    """A room, two loudspeakers, `measured` places as docs/correction/room.md asks for them, and unseen places round the seat.

    Returns a dictionary: H [speaker, place, frequency] measured with noise, U the same at 40 unseen places without noise,
    the positions, the loudspeaker's own curve, the true modes."""
    rng = np.random.default_rng(seed)
    size = np.array([rng.uniform(3.0, 5.5), rng.uniform(3.8, 7.5), rng.uniform(2.3, 2.9)])    # width, length, height
    beta = np.exp(rng.normal(np.log(0.020), 0.45, 6)); slope = rng.uniform(0.0, 0.5)
    if kind == "shoebox":
        room = Shoebox(size, beta, slope)
    else:
        cut = (rng.uniform(.25, .45)*size[0], rng.uniform(.2, .4)*size[1])
        room = LRoom(size, cut, beta, slope)
    W = size[0]
    base = rng.uniform(.5, .62)*W; mid = W/2+rng.uniform(-.35, .35)*(W-base)*.6
    y = rng.uniform(.35, .9); z = rng.uniform(.7, 1.0)
    src = [np.array([mid-base/2, y+rng.uniform(-.05, .05), z]), np.array([mid+base/2, y, z])]
    seat = np.array([mid+rng.normal(0, .05), min(y+base*rng.uniform(.9, 1.35), (size[1] if kind == "shoebox" else size[1]*.6)-.5), rng.uniform(.95, 1.2)])
    # The room page: middle, then left, right, front, back, up; more places at random round the seat.
    fixed = np.array([[0, 0, 0], [-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, .6]])*spread
    more = rng.uniform(-1, 1, (12, 3))*np.array(grid)
    order = np.vstack([fixed, more])[:measured] if measured > 3 else fixed[[0, 1, 2]][:measured]
    told = seat+order; places = told+rng.normal(0, .015, order.shape)
    unseen = seat+rng.uniform(-1, 1, (40, 3))*np.array(grid)
    kindof = rng.choice(["closed", "reflex"]); f0 = rng.uniform(28, 55)
    sp = speaker(F, kindof, f0, rng.uniform(.6, .9))
    H = np.array([room.response(F, s, places) for s in src])*sp
    U = np.array([room.response(F, s, unseen) for s in src])*sp
    if noise:
        # Rumble of a house: rises 6 dB per octave towards the bass; 45 to 60 dB below the sweep at 100 Hz.
        level = 10**(-rng.uniform(45, 60)/20)*np.sqrt(np.mean(np.abs(H[:, :, 300:500])**2))*(100/np.maximum(F, 10))
        H = H+level*(rng.normal(size=H.shape)+1j*rng.normal(size=H.shape))/np.sqrt(2)
    return dict(H=H, U=U, told=told-seat, unseen=unseen-seat, sp=sp, f0=f0, kind=kindof, room=room, src=src, seat=seat, size=size, places=places)

def cached(seed, kind="shoebox", **more):
    """The same scene from a file, if it was made before. The files go to ZF_ROOM_CACHE or /var/tmp/zf-rooms."""
    import pickle, hashlib, pathlib
    folder = pathlib.Path(os.environ.get("ZF_ROOM_CACHE", "/var/tmp/zf-rooms")); folder.mkdir(parents=True, exist_ok=True)
    key = hashlib.sha1((repr((seed, kind, sorted(more.items())))+pathlib.Path(__file__).read_text()).encode()).hexdigest()[:16]
    file = folder/f"{key}.pkl"
    if not file.exists():
        file.write_bytes(pickle.dumps(scene(seed, kind, **more)))
    return pickle.loads(file.read_bytes())
