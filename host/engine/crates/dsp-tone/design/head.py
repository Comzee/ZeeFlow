# SPDX-License-Identifier: MIT
"""What two loudspeakers give the two ears: a rigid sphere for a head, by the exact series.

SOURCE: public | sound on a rigid sphere: Lord Rayleigh 1904; form and normalisation as in R. O. Duda and W. L. Martens,
"Range dependence of the response of a spherical head model", JASA 104(5), 1998. Written here from the wave equation (the
Wronskian of the spherical Bessel functions), no code taken.
Time runs as exp(+jwt), so a delay is a falling phase.
"""
import numpy as np
from scipy.special import spherical_jn, spherical_yn, eval_legendre
C = 343.956            # m/s, the engine's value (delay.rs)

def sphere(hz, degrees, radius=0.0875, metres=None):
    """Pressure on the sphere `degrees` away from the direction of the source, re the free field at its centre."""
    hz = np.atleast_1d(np.asarray(hz, float)); u = (2*np.pi*hz*radius/C)[:, None]
    m = np.arange(int(np.ceil(1.6*u.max() + 14)) + 1); use = m <= np.ceil(1.6*u + 14)      # more orders only overflow
    with np.errstate(all="ignore"):
        dh = spherical_jn(m, u, True) - 1j*spherical_yn(m, u, True); part = (2*m+1)*eval_legendre(m, np.cos(np.radians(degrees)))
        if metres is None:
            return -1j/u[:, 0]**2*np.sum(np.where(use, part*(1j**(m % 4))/dh, 0), 1)
        rho = metres/radius; h = spherical_jn(m, u*rho) - 1j*spherical_yn(m, u*rho)
        return -rho/u[:, 0]*np.exp(1j*u[:, 0]*rho)*np.sum(np.where(use, part*h/dh, 0), 1)

def speaker(hz, angle=30.0, ear=90.0, radius=0.0875, metres=None):
    """The near and the far ear for one loudspeaker at `angle`; `ear`: where the ears sit, degrees from the front."""
    return sphere(hz, ear-angle, radius, metres), sphere(hz, ear+angle, radius, metres)

def ratio(hz, **k):
    near, far = speaker(hz, **k); return far/near

if __name__ == "__main__":
    f = np.array([50, 100, 200, 300, 500, 700, 1000, 1500, 2000, 3000, 5000, 8000, 12000, 16000.])
    print("check: 0 degrees at 16 kHz", 20*np.log10(abs(sphere([16000.], 0)))[0], "dB (6.02 wanted); 20 Hz", abs(sphere([20.], 60))[0])
    print("point source at 100 m against plane wave:", np.abs(sphere(f, 60, metres=100.)/sphere(f, 60)-1).max())
    a = .0875/C; print("Kuhn: bass 3 a/c sin 30 =", 3*a*.5e6, "us; Woodworth, treble:", a*(np.pi/6+.5)*1e6, "us")
    for name, k in {"far, ears at 90": {}, "2 m, ears at 90": dict(metres=2.), "2 m, ears at 100": dict(metres=2., ear=100.)}.items():
        fine = np.geomspace(20, 20000, 4000); ph = np.unwrap(np.angle(ratio(fine, **k))); r = ratio(f, **k)
        print(name); print("  Hz      ", *(f"{x:7.0f}" for x in f))
        print("  ILD, dB ", *(f"{-20*np.log10(abs(x)):7.2f}" for x in r))
        print("  ITD, us ", *(f"{-1e6*np.interp(x, fine, ph)/2/np.pi/x:7.0f}" for x in f))
        H = (1-r)/(1+r)
        print("  side tone", *(f"{10*np.log10((1+abs(h)**2)/2):6.2f}" for h in H))
        print("  reach    ", *(f"{20*np.log10((abs(1+h)+abs(1-h))/2):6.2f}" for h in H))
