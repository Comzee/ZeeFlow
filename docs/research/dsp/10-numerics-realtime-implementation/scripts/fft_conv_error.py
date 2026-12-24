# SPDX-License-Identifier: MIT
"""fft_conv_error.py: error of FFT (overlap-save) convolution against an integer-exact reference.

The input and the taps are put on dyadic grids (x = integer / 2^23, i.e. 24-bit PCM; h = integer / 2^30), so
every value is exactly representable in binary64 and the exact linear convolution is an integer / 2^53. That
integer is computed exactly with a three-prime number-theoretic transform (NTT) in numpy uint64 arithmetic and
reconstructed by the Chinese remainder theorem in Python integers. The float FFT convolutions (scipy.fft, i.e.
pocketfft, in binary64 and binary32) of the same values are compared with it.

Set-up per transform size K (the realistic case for an x16 interpolator):
  taps  h: Kaiser(beta=20) windowed sinc for interpolation by L=16, N = K/4 taps (gain 16, so output ~ input),
  input x: 24-bit white noise at full scale, zero-stuffed by 16 (one non-zero sample in 16),
  one overlap-save block: the K - N + 1 valid outputs of a K-point circular convolution.
Variants:
  f64          : x, h, spectra and arithmetic in binary64 (rfft / irfft)
  f32          : x and h rounded to binary32, binary32 FFTs
  f64 H->f32   : binary64 FFTs but the stored filter spectrum rounded to binary32 (a memory-saving idea)
  f32 x,h exact: as f32 but the reference is the exact convolution of the binary32-rounded taps, i.e. the
                 FFT arithmetic error alone (taps on the 2^-30 grid are not all exact in binary32)
Reported: rms and max error over (a sample of) the valid outputs, in dB re full scale (1.0), and the rms error in
units of u * rms(y) to test the c * sqrt(log2 K) law.

Run: python3 fft_conv_error.py > fft_conv_error.out   (peak memory ~0.6 GB at K = 2^22)
"""
import sys
import numpy as np
import scipy.fft as sfft

PRIMES = [(998244353, 3), (469762049, 3), (167772161, 3)]  # p = c*2^k + 1, primitive root 3; lengths up to 2^23, set by the first prime


def bitrev_perm(n):
    lg = n.bit_length() - 1
    idx = np.arange(n, dtype=np.uint64)
    rev = np.zeros(n, dtype=np.uint64)
    for b in range(lg):
        rev |= ((idx >> np.uint64(b)) & np.uint64(1)) << np.uint64(lg - 1 - b)
    return rev.astype(np.int64)


def powers(w, m, p):
    """[w^0, ..., w^(m-1)] mod p by doubling (vectorised)."""
    arr = np.array([1], dtype=np.uint64)
    wp = w % p
    while arr.size < m:
        arr = np.concatenate([arr, (arr * np.uint64(wp)) % np.uint64(p)])
        wp = wp * wp % p
    return arr[:m]


def ntt(a, p, g, inverse, perm):
    n = a.size
    a = a[perm].copy()
    P = np.uint64(p)
    length = 2
    while length <= n:
        w = pow(g, (p - 1) // length, p)
        if inverse:
            w = pow(w, p - 2, p)
        half = length // 2
        tw = powers(w, half, p)
        A = a.reshape(-1, length)
        u = A[:, :half].copy()
        v = (A[:, half:] * tw) % P
        A[:, :half] = (u + v) % P
        A[:, half:] = (u + P - v) % P
        a = A.reshape(-1)
        length *= 2
    if inverse:
        ninv = pow(n, p - 2, p)
        a = (a * np.uint64(ninv)) % P
    return a


def exact_circular_conv(xi, hi, K, sample_idx):
    """exact integer circular convolution of length K, returned only at sample_idx (Python ints)."""
    perm = bitrev_perm(K)
    res = []
    for p, g in PRIMES:
        xa = np.zeros(K, dtype=np.uint64)
        ha = np.zeros(K, dtype=np.uint64)
        xa[: xi.size] = (xi % p).astype(np.uint64)
        ha[: hi.size] = (hi % p).astype(np.uint64)
        X = ntt(xa, p, g, False, perm)
        H = ntt(ha, p, g, False, perm)
        Y = ntt((X * H) % np.uint64(p), p, g, True, perm)
        res.append(Y[sample_idx].astype(object))
        del xa, ha, X, H, Y
    (p1, _), (p2, _), (p3, _) = PRIMES
    a1, a2, a3 = res
    # Garner, then centre to the symmetric range
    inv_p1_mod_p2 = pow(p1, p2 - 2, p2)
    inv_p1p2_mod_p3 = pow(p1 * p2 % p3, p3 - 2, p3)
    t2 = ((a2 - a1) % p2) * inv_p1_mod_p2 % p2
    t3 = ((a3 - a1 - p1 * t2) % p3) * inv_p1p2_mod_p3 % p3
    v = a1 + p1 * t2 + p1 * p2 * t3
    P = p1 * p2 * p3
    v = np.array([int(z) - P if int(z) > P // 2 else int(z) for z in v], dtype=object)
    return v


def kaiser_sinc(N, L, beta=20.0):
    n = np.arange(N, dtype=np.float64)
    t = (n - (N - 1) / 2) / L
    w = np.kaiser(N, beta)
    return np.sinc(t) * w  # gain L at DC for zero-stuffed input (sum ~ L)


def run(lgK, rng, L=16, nsample=1 << 15, kind="white"):
    K = 1 << lgK
    N = K // 4
    B = K - N + 1
    h = kaiser_sinc(N, L)
    hi = np.round(h * 2.0**30).astype(np.int64)
    h64 = hi.astype(np.float64) / 2.0**30
    nin = (K + L - 1) // L
    if kind == "white":
        xs = rng.integers(-(2**23), 2**23, size=nin, dtype=np.int64)
    else:  # "tone": full-scale sine exactly on a bin of the K/L-point input block (energy in one bin + images)
        m = (K // L) // 40 + 1  # about 1.1 kHz at 44.1 kHz input
        xs = np.round((2**23 - 1) * np.sin(2 * np.pi * m * np.arange(nin) / (K // L))).astype(np.int64)
    xi = np.zeros(K, dtype=np.int64)
    xi[::L] = xs[: (K + L - 1) // L][: xi[::L].size]
    x64 = xi.astype(np.float64) / 2.0**23
    valid = np.arange(N - 1, K)  # overlap-save valid outputs
    if valid.size > nsample:
        sel = np.sort(rng.choice(valid, nsample, replace=False))
    else:
        sel = valid
    yex = exact_circular_conv(xi, hi, K, sel)
    # reference as double-double: hi part and lo part (exact integer / 2^53)
    scale = 2.0**53
    yhi = np.array([float(v) for v in yex])
    ylo = np.array([float(int(v) - int(f)) for v, f in zip(yex, yhi)])
    yhi /= scale
    ylo /= scale
    out = {}
    # f64
    Hs = sfft.rfft(h64, K)
    y = sfft.irfft(sfft.rfft(x64, K) * Hs, K)
    out["f64"] = (y[sel] - yhi) - ylo
    # f64 FFTs, H stored in f32
    Hs32 = Hs.astype(np.complex64).astype(np.complex128)
    y = sfft.irfft(sfft.rfft(x64, K) * Hs32, K)
    out["f64 H->f32"] = (y[sel] - yhi) - ylo
    # f32 throughout
    h32 = h64.astype(np.float32)
    x32 = x64.astype(np.float32)  # exact: 24-bit values
    y32 = sfft.irfft(sfft.rfft(x32, K) * sfft.rfft(h32, K), K)
    assert y32.dtype == np.float32
    out["f32"] = (y32[sel].astype(np.float64) - yhi) - ylo
    # f32 arithmetic error alone: exact reference for the binary32-rounded taps (h32 on a 2^-? grid; use float64
    # FFT of the rounded taps as reference: its own error is ~1e-16, 150 dB below the f32 error)
    yref32 = sfft.irfft(sfft.rfft(x64, K) * sfft.rfft(h32.astype(np.float64), K), K)
    out["f32 arith only"] = y32[sel].astype(np.float64) - yref32[sel]
    yrms = np.sqrt(np.mean(yhi**2))
    return K, N, B, yrms, out


def main():
    rng = np.random.default_rng(20261221)
    u64, u32 = 2.0**-53, 2.0**-24
    print("# fft_conv_error.py: overlap-save FFT convolution vs integer-exact reference (3-prime NTT)")
    print("# x16 interpolator, N = K/4 Kaiser(20) sinc taps, 24-bit white input zero-stuffed by 16")
    print("# columns: rms error dBFS / max error dBFS / rms error in units of u*rms(y) / that divided by sqrt(log2 K)")
    args = sys.argv[1:]
    kind = "white"
    if args and args[0] == "tone":
        kind = "tone"
        args = args[1:]
        print("# INPUT: full-scale sine on an exact bin of the input block (Percival's 'unlucky' single-bin case)")
    lgs = [int(a) for a in args] or [10, 12, 14, 16, 18, 20, 22]
    for lg in lgs:
        K, N, B, yrms, out = run(lg, rng, kind=kind)
        print(f"\n## K = 2^{lg} = {K}, N = {N} taps, B = {B} outputs/block, rms(y) = {yrms:.4f} "
              f"({20*np.log10(yrms):.1f} dBFS)")
        for name, e in out.items():
            u = u64 if name.startswith("f64") and "H->f32" not in name else u32
            rms = np.sqrt(np.mean(e**2))
            mx = np.max(np.abs(e))
            k = rms / (u * yrms)
            print(f"{name:16s} {20*np.log10(rms):8.1f} {20*np.log10(mx):8.1f}   {k:7.3f}   {k/np.sqrt(lg):6.3f}")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
