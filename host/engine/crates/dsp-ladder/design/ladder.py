#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What a resistor ladder makes of the words: the old shapers beside the new ones.

    cargo build --release -p dsp-ladder --example words      first; WORDS=path/to/words if the program is elsewhere
    python3 ladder.py tones [BITS] [RATE ...]     tones of -60 and -100 dBFS, medians over 8 random ladders
    python3 ladder.py lift                        how far to lift the music: gain and price at every level
    python3 ladder.py dithers                     larger ultrasonic dithers and an alternating lift, against the constant one
    python3 ladder.py ramp                        can the coming and going of the lift be heard?
    python3 ladder.py place                       where exactly to put the lift, over levels and word lengths
    python3 ladder.py kinds                       other ladders: sign and magnitude, better, worse, slower
    python3 ladder.py bits                        how many bits to send to a ladder good to 18
    python3 ladder.py second                      the same tones in the other model of the program, dsp-dither/design/ladder.py
    python3 ladder.py music [0 1 2 3]             loud, quiet, quieter, spoken: how much of the error stands over the threshold and the masking
Each takes about a minute or less on a free machine. SPL=100 in front: with 100 dB SPL for full scale instead of 110.

**The ladder.** The word plus half of full scale is a number of BITS bits; bit k switches the weight 2^k. "Good to G bits" means here:
- *mismatch*: each weight is off by a random part, sigma one step of G bits at half scale;
- *half-scale switch*: the largest weight is off by another two such steps, up or down;
- *settling*: each switch has its own delay, sigma 2 ns. A late switch leaves an area of weight x delay, once for each time it turns;
- *charge*: each switch that turns, up or down, adds the same area, `CHARGE` of full scale x one sample at 705.6 kHz.
SOURCE: own | the model; mechanisms as in docs/research/dsp/08-dac-architecture/r2r-ladder-dacs.md section 4. For scale: the half-scale step of a real
        ladder of this coding was 56 to 89 ppm of full scale (gustard-r26-evidence.md section 2); 16 good bits give a median of 67 ppm here.
        CHARGE is 0.04 nV s on 5.6 V peak to peak; the AD5791's data sheet has 0.4 nV s of digital feedthrough."""
import os
import subprocess
import sys
import numpy as np
from hearing import RATES, db, erb, threshold

TOOL = os.environ.get('WORDS', os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../target/release/examples/words'))
CHARGE, DELAY, N = 5e-6, 2e-9, 1 << 18
FULL_SCALE_SPL = float(os.environ.get('SPL', 110))           # SOURCE: own | chosen as loud: a tone at full scale is then as loud as a rock concert
LIFT = 4 / 3 / 1024


def words(x, name, rate, bits, seed=1):
    r = subprocess.run([TOOL, name, str(rate), str(bits), str(seed)], input=np.asarray(x, '<f8').tobytes(), stdout=subprocess.PIPE, check=True)
    return np.frombuffer(r.stdout, '<i4').astype(np.int64)


class Ladder:
    def __init__(self, bits, good, seed, rate, mismatch=1.0, half=2.0, delay=DELAY, charge=CHARGE, signed=False):
        rng = np.random.default_rng([seed, 77])
        step, self.bits, self.signed = 2.0 ** (1 - good), bits, signed
        weight = 2.0 ** np.arange(bits)
        side = np.sign(rng.standard_normal())
        draw = lambda: rng.standard_normal(24)[:bits][::-1]                  # from the largest switch down: one ladder, whatever the word length
        off = mismatch * step * draw()
        off[-1] += 0 if signed else side * half * step
        self.off, self.late = weight * off, weight * draw() * delay * rate
        self.charge, self.other_half = charge * rate / 705600 * 2.0 ** (bits - 1), 1 + side * half * step          # sign and magnitude: two ladders of unequal size

    def error(self, word):
        """What the ladder adds to the words, in steps, as the mean over each sample."""
        code = np.abs(word) if self.signed else word + 2 ** (self.bits - 1)
        low, span = code.min(), int(code.max() - code.min()) + 1
        used = np.arange(low, low + span)
        on = (used[:, None] >> np.arange(self.bits)) & 1
        at, sign = code - low, np.where(word < 0, -1, 1) if self.signed else 1
        static, late = (on @ self.off)[at] * sign, (on @ self.late)[at] * sign
        if self.signed:
            static = static + np.where(word < 0, word * (self.other_half - 1), 0)
        before = np.roll(code, 1)
        before[0] = code[0]
        turned = np.bitwise_count((code ^ before).astype(np.uint64)).astype(float)
        if self.signed:
            turned += np.diff(word < 0, prepend=word[0] < 0)
        return static - np.diff(late, prepend=late[0]) + self.charge * turned


def analyse(error, k, rate, bits):
    """error in steps; the tone is at bin k. dBFS: harmonics 2 to 9, all else from 20 Hz to 20 kHz but the tone's own line;
    dB: the hearing band where harmonics and noise stand highest over the threshold, with a full scale of FULL_SCALE_SPL."""
    # SOURCE: common | Hann window: a line centred on a bin reaches exactly three bins; its noise bandwidth is 1.5 bins
    n = len(error)
    line = (np.abs(np.fft.rfft((error - error.mean()) * np.hanning(n + 1)[:n])) * 4 / n * 2.0 ** (1 - bits)) ** 2
    f, last = np.arange(len(line)) * rate / n, int(20000 / (k * rate / n))
    spread = line / 1.5
    for j in range(1, last + 1):
        spread[k * j - 2:k * j + 3] = 0
    rest = spread[(f >= 20) & (f < 20000)].sum()
    for j in range(2, last + 1):
        spread[k * j] = line[k * j]
    total, worst = np.concatenate([[0], np.cumsum(spread)]), -999.0
    for c in np.geomspace(60, 16000, 150):
        lo, hi = int(max(c - erb(c) / 2, 20) * n / rate), int((c + erb(c) / 2) * n / rate) + 1
        worst = max(worst, db(total[hi] - total[lo]) + FULL_SCALE_SPL - threshold(np.array(c)))
    return db(line[[k * j for j in range(2, 10) if j <= last]].sum()), db(rest), worst


def tone(level, k, bits, n=N):
    return 10 ** (level / 20) * np.sin(2 * np.pi * k * np.arange(n) / n)


def played(name, level, rate, bits, hz=1000, seeds=8, add=0, good=None, skip=0.16, **kind):
    """Medians over the ladders. The first moments, in which the lift comes in, are played but not analysed."""
    k, lead = round(hz * N / rate), int(skip * rate)
    x = 10 ** (level / 20) * np.sin(2 * np.pi * k * (np.arange(N + lead) - lead) / N)
    y = words(x + add if np.isscalar(add) else x + add[:len(x)], name, rate, bits)
    base = y - x * 2.0 ** (bits - 1)
    ladders = [Ladder(bits, good or bits, s, rate, **kind) for s in range(seeds)]
    tone_, noise = np.exp(2j * np.pi * k * np.arange(N) / N), base[lead:] - base[lead:].mean()
    noise = noise - 2 * (np.vdot(tone_, noise) / N * tone_).real          # the music's scale of 0.9987 is no noise
    return np.array([analyse((base + l.error(y))[lead:], k, rate, bits) for l in ladders]), db(np.var(noise))


def tones(bits, rates):
    print('%d-bit words into ladders good to %d bits. Tone of 1 kHz. dBFS: harmonics 2-9 / other noise to 20 kHz; then the worst hearing band against the' % (bits, bits))
    print('threshold, full scale at %d dB SPL. Medians of 8 random ladders; in brackets the worst ladder. "all": noise in all, dB against one step^2' % FULL_SCALE_SPL)
    print('   rate  shaper             -60 dBFS                               -100 dBFS                              all')
    for rate in rates:
        for name in [RATES[rate]] + ['clear-24-even'] * (rate > 7e5) + ['ladder-quiet', 'ladder-lifted']:
            r = [played(name, level, rate, bits) for level in (-60, -100)]
            cell = lambda v: '%7.1f /%7.1f  %+6.1f (%+6.1f)' % (*np.median(v, 0), v[:, 2].max())
            print('%7d  %-16s %s     %s  %6.1f' % (rate, name, cell(r[0][0]), cell(r[1][0]), r[0][1]), flush=True)


def lift():
    rate = 705600
    print('16 bits, 705.6 kHz: the worst hearing band against the threshold (dB, full scale 110 dB SPL, no masking by the tone) for each level of the tone')
    print('  lift, dBFS      ' + ''.join('%8d' % v for v in (-100, -80, -70, -60, -56, -50, -40, -30, -20)))
    for size, label in ((0, 'none'), (LIFT / 16, None), (LIFT / 4, None), (LIFT / 2, None), (1 / 1024, None), (LIFT, None), (2 * LIFT, None)):
        row = [np.median(played('ladder-quiet', v, rate, 16, add=size, seeds=6)[0], 0)[2] for v in (-100, -80, -70, -60, -56, -50, -40, -30, -20)]
        print('  %-16s' % (label or '%.1f' % (2 * db(size))) + ''.join('%8.1f' % v for v in row), flush=True)


def place(some):
    """The switches' charge alone: it depends on the place and not on the ladder, and it is what is left with the lift."""
    levels = np.arange(-112, -59, 4)
    print('705.6 kHz, charge only: worst hearing band against the threshold, for tones from -112 to -60 dBFS in steps of 4 dB')
    print('  bits  place, steps          mean   highest')
    for bits in some:
        full = 2 ** (bits - 1)
        rule = int(LIFT * full / 8) * 8 + 1
        for c in sorted({rule + d for d in (-3, -1, 0, 1, 3, 5)} | {int(LIFT * full), rule + 12}):
            row = [place_at(c / full, v, bits) for v in levels]
            print('  %4d  %4d %12s %s %7.1f %9.1f' % (bits, c, bin(c)[2:], '<' if c == rule else ' ', np.mean(row), max(row)), flush=True)


def place_at(add, level, bits, rate=705600, n=1 << 17):
    k, lead = round(1000 * n / rate), int(0.062 * rate)
    x = 10 ** (level / 20) * np.sin(2 * np.pi * k * (np.arange(n + lead) - lead) / n)
    y = words(x + add, 'ladder-quiet', rate, bits)
    return analyse((y - x * 2.0 ** (bits - 1) + Ladder(bits, bits, 1, rate, mismatch=0, half=0, delay=0).error(y))[lead:], k, rate, bits)[2]


def dithers():
    rate, rng = 705600, np.random.default_rng(5)
    n = N + int(rate * 0.16)
    turn = np.where(np.arange(n) % 2, 1.0, -1.0)
    print('16 bits, 705.6 kHz, on top of `ladder-quiet`. Harmonics / noise / worst band against the threshold at -60 and at -100 dBFS; noise in all, dB against one step^2')
    step = 2.0 ** -15
    high = lambda a: a * step * turn * rng.uniform(0, 2, n)
    for label, add in (('nothing', 0), ('random, at half the rate, 2 steps', high(2)), ('the same, 8 steps', high(8)), ('alternating, 1.5 steps', 1.5 * step * turn),
                       ('alternating, 5.3 steps', 16 / 3 * step * turn), ('alternating, 43 steps', LIFT * turn), ('constant, 5.3 steps', LIFT / 8), ('constant, 43 steps', LIFT)):
        r = [played('ladder-quiet', v, rate, 16, add=add, seeds=6) for v in (-60, -100)]
        print('  %-36s' % label + '   '.join('%7.1f /%7.1f %+6.1f' % tuple(np.median(v[0], 0)) for v in r) + '  %6.1f' % r[0][1], flush=True)


def ramp():
    print('The lift comes in: energy in each hearing band against the threshold of a short sound (the tone threshold with 0.2 s of its energy), full scale 110 dB SPL')
    rate = 48000
    t = np.arange(rate) / rate - 0.4
    h = LIFT * 10 ** ((FULL_SCALE_SPL + 3) / 20)                  # a sine of level L has a peak 3 dB above it
    for ms in (0, 5, 20, 50, 100):
        u = np.clip(t / (ms / 1000), 0, 1) if ms else (t >= 0).astype(float)
        x = h * u ** 3 * (u * (u * 6 - 15) + 10)
        d = np.diff(x, prepend=0)                                 # spectrum of a step: that of its slope over i 2 pi f
        f = np.fft.rfftfreq(8 * rate, 1 / rate)[1:]
        energy = np.abs(np.fft.rfft(d, 8 * rate)[1:] / (2 * np.sin(np.pi * f / rate))) ** 2 / rate ** 2 * 2 * f[0]
        over = [db(energy[np.abs(f - c) < erb(c) / 2].sum() / 0.2) - threshold(np.array(c)) for c in np.geomspace(25, 15000, 120)]
        print('  %3d ms: %+.1f dB at %.0f Hz' % (ms, max(over), np.geomspace(25, 15000, 120)[int(np.argmax(over))]))


def kinds():
    rate = 705600
    print('705.6 kHz. Worst hearing band against the threshold, full scale 110 dB SPL, at -60 / -100 dBFS, medians of 6 ladders')
    cases = [('as above, 16 bits', 16, {}), ('mismatch only', 16, dict(half=0, delay=0, charge=0)), ('half-scale step only', 16, dict(mismatch=0, delay=0, charge=0)),
             ('delays only', 16, dict(mismatch=0, half=0, charge=0)), ('delays of 20 ns', 16, dict(delay=2e-8)), ('charge only', 16, dict(mismatch=0, half=0, delay=0)),
             ('charge 10 times', 16, dict(charge=5e-5)), ('16-bit words, ladder good to 14', 16, dict(good=14)), ('18-bit words, ladder good to 16', 18, dict(good=16)),
             ('sign and magnitude, 16 bits', 16, dict(signed=True)), ('sign and magnitude, 20 bits', 20, dict(signed=True)), ('a perfect ladder', 16, dict(mismatch=0, half=0, delay=0, charge=0))]
    names = ('slope-15', 'clear-24-even', 'ladder-quiet', 'ladder-lifted')
    print('  %-34s' % '' + ''.join('%18s' % n for n in names))
    for label, bits, kind in cases:
        print('  %-34s' % label + ''.join('%9.1f /%7.1f' % tuple(np.median(played(n, v, rate, bits, seeds=6, **kind)[0], 0)[2] for v in (-60, -100)) for n in names), flush=True)


def bits():
    print('Ladders good to 18 bits: worst hearing band against the threshold at -60 / -80 / -100 dBFS, full scale 110 dB SPL; medians of 6 ladders')
    for rate in (96000, 192000, 384000, 705600):
        for name in (RATES[rate], 'ladder-lifted'):
            print('  %6d  %-14s' % (rate, name) + ''.join('   %d bits %6.1f %6.1f %6.1f' % (b, *(np.median(played(name, v, rate, b, seeds=6, good=18)[0], 0)[2] for v in (-60, -80, -100))) for b in (16, 17, 18, 20)), flush=True)


def scenes():
    """Six seconds each at 44.1 kHz, full scale 1. Unlike real ones: no room, no noise of microphones, notes from sines, speech without words."""
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../dsp-level/design'))
    import music
    from scipy.signal import butter, sosfilt
    yield 'loud master, -0.1 dBFS', music.master(music.track(1, 118, seconds=6), 6)[0] * 0.99
    quiet = music.track(3, 70, seconds=6, drums=0, hats=0, bass=0.3, pad=0.4, pluck=0.8)[0]
    quiet = quiet / np.abs(quiet).max()
    fade = 10 ** (-np.linspace(0, 45, len(quiet)) / 20)
    yield 'plucked strings, -30 dBFS, fading to -75', quiet * 10 ** (-30 / 20) * fade
    yield 'the same, -55 dBFS, fading to -100', quiet * 10 ** (-55 / 20) * fade
    rng, t = np.random.default_rng(9), np.arange(6 * 44100) / 44100
    pitch = np.cumsum(110 + 25 * np.sin(2 * np.pi * 0.6 * t)) / 44100
    voice = sum(np.sin(2 * np.pi * h * pitch) / h for h in range(1, 40)) + 0.3 * rng.standard_normal(len(t))
    voice = sum(sosfilt(butter(2, [c * 0.85, c * 1.15], 'band', fs=44100, output='sos'), voice) * g for c, g in ((600, 1), (1400, 0.5), (2700, 0.3)))
    syllables = np.clip(np.sin(2 * np.pi * 3.3 * t) + 0.3 * np.sin(2 * np.pi * 0.7 * t), 0, 1) ** 1.5
    voice = voice * syllables
    yield 'speech, -20 dBFS', voice / np.abs(voice).max() * 0.1


def bands(x, rate):
    """Level of each hearing band in each 93 ms, in dB SPL as power."""
    size = int(rate * 0.0929 / 2) * 2
    centres, f, w = np.geomspace(60, 15000, 60), np.fft.rfftfreq(size, 1 / rate), np.hanning(size + 1)[:size]
    top = int(17000 * size / rate)
    pick = np.array([np.abs(f[:top] - c) < np.maximum(erb(c) / 2, 0.6 * rate / size) for c in centres], float)
    frames = np.lib.stride_tricks.sliding_window_view(x, size)[::size // 2]
    lines = np.array([np.abs(np.fft.rfft(g * w)[:top]) ** 2 for g in frames])
    return centres, lines @ pick.T * (4 / size) ** 2 / 1.5 * 10 ** (FULL_SCALE_SPL / 10)


def unheard(x, rate):
    """The higher of threshold and masking by the music."""
    # SOURCE: public | M. R. Schroeder, B. S. Atal, J. L. Hall, JASA 66(6), 1979: spreading of masking over critical bands; here over ERB numbers,
    #         and 14 dB under the masker, the careful value for a tone. A rough model: treat 3 dB either way as nothing.
    centres, level = bands(x, rate)
    number = 21.4 * np.log10(1 + 0.00437 * centres)
    d = number[:, None] - number[None, :] + 0.474                                   # band masked - band masking
    spread = 10 ** ((15.81 + 7.5 * d - 17.5 * np.sqrt(1 + d * d) - 14) / 10)
    return np.maximum(10 ** (threshold(centres) / 10), level @ spread.T)


def music(which):
    from scipy.signal import resample
    rate, n = 176400, 3
    print('16-bit words at 176.4 kHz into 3 ladders good to 16 bits, full scale %d dB SPL. Error over the higher of threshold and masking:' % FULL_SCALE_SPL)
    print('share of all moments and hearing bands / mean excess there / highest, dB. "alone" is the shaper into a ladder without fault')
    for i, (label, x) in enumerate(scenes()):
        if which and i not in which:
            continue
        x = np.clip(resample(x, len(x) * rate // 44100), -1, 1)
        skip = int(0.16 * rate)
        floor = unheard(x[skip:], rate)
        for name in ('triangular', 'shelf-9', 'ladder-quiet', 'ladder-lifted'):
            y, r = words(x, name, rate, 16), []
            for extra in [0 * x] + [Ladder(16, 16, s, rate).error(y) for s in range(n)]:
                e = y + extra
                e = ((e - e.mean()) - x * np.dot(x, e) / np.dot(x, x))[skip:] / 32768      # a change of level is no error
                over = db(bands(e, rate)[1] / floor)
                r.append((100 * (over > 0).mean(), over[over > 0].mean() if (over > 0).any() else 0.0, over.max()))
            print('  %-42s %-14s alone %5.1f %% /%5.1f /%6.1f    ladders %5.1f %% /%5.1f /%6.1f' % (label, name, *r[0], *np.median(r[1:], 0)), flush=True)


def second():
    import importlib.util
    spec = importlib.util.spec_from_file_location('other', os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../dsp-dither/design/ladder.py'))
    other = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(other)
    n, rate, lead = other.N, other.RATE, 1 << 17
    k = round(1000 / rate * n) / n
    print('The model of dsp-dither: no delays, no charge, no extra half-scale step; every weight off by 0.002 % (sigma). 705.6 kHz.')
    print('Harmonics 2-9 / noise to 20 kHz in dBFS, mean power of 5 ladders')
    for bits in (16, 18, 20):
        for level in (-60, -100):
            for name in ('slope-15', 'clear-24-even', 'ladder-quiet', 'ladder-lifted'):
                x = 10 ** (level / 20) * np.sin(2 * np.pi * k * (np.arange(n + lead) - lead))
                w = words(x, name, rate, bits)[lead:]
                got = np.array([other.analyse(other.convert(w, bits, other.ladder(24 - bits, s, 2e-5)), k) for s in range(5)])
                print('  %d bits, %4d dBFS   %-14s %7.1f / %7.1f' % (bits, level, name, *db((10 ** (got / 10)).mean(0))), flush=True)


if __name__ == '__main__':
    what = sys.argv[1] if len(sys.argv) > 1 else ''
    if what == 'tones':
        numbers = [int(v) for v in sys.argv[2:]]
        tones(numbers[0] if numbers else 16, numbers[1:] or [r for r in RATES if r < 1e6])
    elif what in ('lift', 'dithers', 'ramp', 'kinds', 'bits', 'second'):
        globals()[what]()
    elif what == 'place':
        place([int(v) for v in sys.argv[2:]] or [16, 18, 20])
    elif what == 'music':
        music([int(v) for v in sys.argv[2:]])
    else:
        sys.exit(__doc__)
