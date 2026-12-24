#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Scan a folder of FLAC files (read only) and measure, per track, streaming in chunks (bounded memory):
  sample peak; ideal band-limited true peak (8x periodic-sinc FFT interpolation of 65,536-sample blocks with a
  4,096-sample guard each side, parabolic refinement of the top point); BS.1770-5 Annex 2 true peak (the standard's
  48-tap 4x filter, 44.1/48 kHz sources only); number of 8x points and of separate events above 0 dBFS;
  runs of >= 3 consecutive equal samples at the track's sample peak (hard-clip signature); BS.1770 integrated loudness
  (K-weighting from the analogue prototype at the file's rate, 400 ms blocks, 75 % overlap, -70 LUFS and -10 LU gates);
  DC offset; loudness range is not computed.
Speed-up (stated in the doc): the 8x interpolation is run only on blocks whose own sample peak is within 6 dB of the
running track sample peak or above -6 dBFS. A block below both cannot hold the track's true peak or an over unless its
overshoot exceeds 6 dB, which the band-limited bound allows only for adversarial signals (isp_optimal_bound_lp.out).
Resumable: rows already in <out.tsv> are skipped; stops cleanly after <budget_s> seconds.
Usage: library_truepeak_scan.py <music dir> <out.tsv> [budget_s=540]
"""
import sys, os, json, subprocess, math, time
import numpy as np
from scipy import signal

P0 = [0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875, 0.1373291015625,
      0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250, 0.0148925781250, -0.0083007812500]
P1 = [-0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500, 0.4650878906250,
      0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625, 0.0330810546875, -0.0189208984375]
PH = [np.array(P0), np.array(P1), np.array(P1[::-1]), np.array(P0[::-1])]
B, M, L = 65536, 4096, 8
HDR = ["path", "fs", "bits", "ch", "dur_s", "date", "genre", "sp_dbfs", "tp_bs1770_dbtp", "tp_8xgrid_db",
       "tp_ideal_db", "n_over_8x", "n_over_events", "fullscale_runs3", "lufs", "dc_dbfs"]


def probe(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                          "stream=sample_rate,channels,bits_per_raw_sample:format_tags=date,year,genre,originaldate",
                          "-of", "json", path], capture_output=True, text=True, timeout=60)
    j = json.loads(out.stdout)
    st = j["streams"][0]
    tags = {k.lower(): v for k, v in j.get("format", {}).get("tags", {}).items()}
    return int(st["sample_rate"]), int(st["channels"]), st.get("bits_per_raw_sample", ""), tags


def kfilters(fs):
    f0, G, Q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    K = math.tan(math.pi * f0 / fs); Vh = 10 ** (G / 20); Vb = Vh ** 0.4996667741545416
    a0 = 1 + K / Q + K * K
    b1 = np.array([(Vh + Vb * K / Q + K * K) / a0, 2 * (K * K - Vh) / a0, (Vh - Vb * K / Q + K * K) / a0])
    a1 = np.array([1, 2 * (K * K - 1) / a0, (1 - K / Q + K * K) / a0])
    f0, Q = 38.13547087602444, 0.5003270373238773
    K = math.tan(math.pi * f0 / fs)
    a2 = np.array([1, 2 * (K * K - 1) / (1 + K / Q + K * K), (1 - K / Q + K * K) / (1 + K / Q + K * K)])
    b2 = np.array([1.0, -2.0, 1.0])
    return (b1, a1), (b2, a2)


def interp8(seg):
    N = len(seg)
    X = np.fft.rfft(seg)
    Y = np.zeros(N * L // 2 + 1, dtype=complex)
    Y[:len(X)] = X
    if N % 2 == 0:
        Y[len(X) - 1] *= 0.5
    return np.fft.irfft(Y, N * L) * L


class Track:
    def __init__(self, fs, ch):
        self.fs, self.ch = fs, ch
        self.sp = 0.0; self.tpg = 0.0; self.tpi = 0.0; self.tp4 = 0.0
        self.nover = 0; self.nev = 0; self.runs = 0; self.n = 0
        self.dcsum = np.zeros(ch)
        (self.b1, self.a1), (self.b2, self.a2) = kfilters(fs)
        self.z1 = [signal.lfilter_zi(self.b1, self.a1) * 0 for _ in range(ch)]
        self.z2 = [signal.lfilter_zi(self.b2, self.a2) * 0 for _ in range(ch)]
        self.S = int(round(0.1 * fs)); self.acc = np.zeros(ch); self.accn = 0; self.sub = []
        self.prev = None  # last M samples of previous chunk (ch, M)
        self.tail4 = None

    def kweight(self, x):
        for c in range(self.ch):
            y, self.z1[c] = signal.lfilter(self.b1, self.a1, x[c], zi=self.z1[c])
            y, self.z2[c] = signal.lfilter(self.b2, self.a2, y, zi=self.z2[c])
            x2 = y * y
            pos = 0
            # accumulate 100 ms sub-blocks
            if c == 0:
                cs = [x2]
            else:
                cs.append(x2)
        n = x.shape[1]; pos = 0
        while pos < n:
            take = min(self.S - self.accn, n - pos)
            for c in range(self.ch):
                self.acc[c] += cs[c][pos:pos + take].sum()
            self.accn += take; pos += take
            if self.accn == self.S:
                self.sub.append(self.acc.sum() / self.S); self.acc[:] = 0; self.accn = 0

    def lufs(self):
        s = np.array(self.sub)
        if len(s) < 4:
            return float("nan")
        z = (s[:-3] + s[1:-2] + s[2:-1] + s[3:]) / 4
        l = -0.691 + 10 * np.log10(np.maximum(z, 1e-30))
        g = z[l > -70]
        if len(g) == 0:
            return float("nan")
        lr = -0.691 + 10 * np.log10(np.mean(g)) - 10
        g2 = z[(l > -70) & (l > lr)]
        return float(-0.691 + 10 * np.log10(np.mean(g2)))

    def block(self, x, final=False):
        """x: (ch, n) new samples (may be empty when final). The 8x path keeps a carry buffer and interpolates a core of
        B samples only once its full M-sample guard on both sides is present (v2: v1 interpolated the last core of each
        2^20-frame chunk without its right guard, so the FFT's wrap-around made phantom peaks at chunk boundaries).
        The track is zero-padded by M samples at both ends (playback from and to silence)."""
        ch, n = x.shape
        if n:
            self.n += n
            self.dcsum += x.sum(axis=1)
            self.sp = max(self.sp, float(np.abs(x).max()))
            if self.fs <= 48000:
                for c in range(ch):
                    seg4 = x[c] if self.tail4 is None else np.concatenate([self.tail4[c], x[c]])
                    for h in PH:
                        y = np.convolve(seg4, h, mode="valid")
                        if len(y):
                            self.tp4 = max(self.tp4, float(np.max(np.abs(y))))
                self.tail4 = [np.concatenate([self.tail4[c], x[c]])[-11:] if self.tail4 is not None else x[c][-11:]
                              for c in range(ch)]
        if self.prev is None:  # carry: M guard samples (zeros at the start) followed by unprocessed samples
            self.prev = np.zeros((ch, M))
        buf = np.concatenate([self.prev, x], axis=1) if n else self.prev
        if final:
            buf = np.concatenate([buf, np.zeros((ch, M))], axis=1)
        thr = max(self.sp * 10 ** (-6 / 20), 10 ** (-6 / 20))
        pos = M
        end_core = len(buf[0]) - M  # last sample index (exclusive) whose right guard is complete
        while pos < end_core and (final or pos + B <= end_core):
            e = min(pos + B, end_core)
            for c in range(ch):
                xc = buf[c]
                core = xc[pos:e]
                if np.max(np.abs(core)) < thr:
                    continue
                y = interp8(xc[pos - M:e + M].astype(np.float64))
                yc = np.abs(y[M * L:M * L + len(core) * L])
                i = int(np.argmax(yc)); v = float(yc[i])
                self.tpg = max(self.tpg, v)
                if v > self.tpi:
                    ref = v
                    if 0 < i < len(yc) - 1:
                        ym, y0, yp = yc[i - 1], yc[i], yc[i + 1]
                        den = ym - 2 * y0 + yp
                        if den < 0:
                            ref = y0 - 0.25 * (ym - yp) * (0.5 * (ym - yp) / den)
                    self.tpi = max(self.tpi, ref)
                ov = yc > 1.0
                if ov.any():
                    self.nover += int(np.count_nonzero(ov))
                    d = np.diff(ov.astype(np.int8))
                    self.nev += int(np.count_nonzero(d == 1)) + int(ov[0])
            pos = e
        self.prev = buf[:, pos - M:]


def flat_runs(x):
    """Values of every run of >= 3 consecutive samples with equal |x| >= 0.5 (flat tops: the hard-clip signature)."""
    ax = np.abs(x)
    m = (ax[1:] == ax[:-1]) & (ax[:-1] >= 0.5)
    if not m.any():
        return np.zeros(0)
    d = np.diff(np.concatenate([[0], m.astype(np.int8), [0]]))
    s = np.flatnonzero(d == 1); e = np.flatnonzero(d == -1)
    keep = (e - s) >= 2
    return ax[s[keep]]


def one(path):
    fs, ch, bits, tags = probe(path)
    t = Track(fs, ch)
    p = subprocess.Popen(["ffmpeg", "-v", "error", "-i", path, "-map", "0:a:0", "-f", "f32le", "-acodec",
                          "pcm_f32le", "-"], stdout=subprocess.PIPE)
    CH = 1 << 20  # frames per chunk
    runvals = []
    while True:
        raw = p.stdout.read(CH * ch * 4)
        if not raw:
            break
        x = np.frombuffer(raw, dtype=np.float32)
        x = x[: (len(x) // ch) * ch].reshape(-1, ch).T.astype(np.float64)
        t.kweight(x)
        t.block(x)
        for c in range(ch):
            runvals.append(flat_runs(x[c]))
    p.wait()
    t.block(np.zeros((ch, 0)), final=True)
    if t.n < fs:
        return None
    rv = np.concatenate(runvals) if runvals else np.zeros(0)
    t.runs = int(np.count_nonzero(rv >= t.sp * 0.9999)) if t.sp > 0 else 0
    dc = float(np.max(np.abs(t.dcsum / t.n)))
    tp4 = t.tp4 if fs <= 48000 else float("nan")
    date = tags.get("originaldate") or tags.get("date") or tags.get("year") or ""
    db = lambda v: f"{20*np.log10(v):.3f}" if v == v and v > 0 else "nan"
    return [path, fs, bits, ch, f"{t.n/fs:.1f}", date, tags.get("genre", ""), db(t.sp), db(tp4), db(t.tpg),
            db(t.tpi), t.nover, t.nev, t.runs, f"{t.lufs():.2f}", f"{20*np.log10(dc) if dc > 0 else -999:.1f}"]


if __name__ == "__main__":
    root, out = sys.argv[1], sys.argv[2]
    budget = float(sys.argv[3]) if len(sys.argv) > 3 else 540
    t0 = time.time()
    files = sorted(os.path.join(d, f) for d, _, fs_ in os.walk(root) for f in fs_ if f.lower().endswith(".flac"))
    done = set()
    if os.path.exists(out):
        with open(out) as f:
            next(f, None)
            done = {line.split("\t")[0] for line in f}
    else:
        with open(out, "w") as f:
            f.write("\t".join(HDR) + "\n")
    todo = [p for p in files if p not in done]
    print(f"{len(files)} files, {len(done)} done, {len(todo)} to do", flush=True)
    n = 0
    with open(out, "a") as f:
        for p in todo:
            if time.time() - t0 > budget:
                break
            try:
                row = one(p)
            except Exception as e:  # noqa
                sys.stderr.write(f"ERR {p}: {e}\n"); row = None
                with open(out + ".err", "a") as fe:
                    fe.write(f"{p}\t{e}\n")
            if row:
                f.write("\t".join(str(v) for v in row) + "\n"); f.flush()
            else:
                f.write("\t".join([p] + ["skip"] * (len(HDR) - 1)) + "\n"); f.flush()
            n += 1
    print(f"processed {n} in {time.time()-t0:.0f} s; remaining {len(todo)-n}", flush=True)
