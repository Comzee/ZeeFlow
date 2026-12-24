#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""What "DAC bits" does on a resistor ladder: a static model.  python3 ladder.py
Needs numpy and the example program: cargo build --release --example requantise; set REQUANTISE to its path if it is elsewhere.

The ladder takes 24-bit offset-binary words. Its lowest bits have wrong weights; optionally the upper ones are slightly off too.
SOURCE: own | this model. The idea of the test is in docs/research/dsp/06-dither-noise-shaping/word-length-and-the-dac.md section 3
SOURCE: public | J. Laako, Roon forum 261032/1430, 2026-09-17: a 1 kHz tone at -120 dB, the highest number of bits without distortion
        https://community.roonlabs.com/t/261032/1430"""
import os
import subprocess
import tempfile
import numpy as np

TOOL = os.environ.get('REQUANTISE', os.path.join(os.path.dirname(os.path.abspath(__file__)), '../../../target/release/examples/requantise'))
db = lambda p: 10 * np.log10(p)

RATE, N = 705600, 1 << 20


def words(x, mode, rate, bits):
    with tempfile.TemporaryDirectory() as d:
        np.asarray(x, '<f8').tofile(d + '/in')
        subprocess.run([TOOL, d + '/in', d + '/out', '--mode', mode, '--rate', str(rate), '--bits', str(bits), '--seed', '1', '--channels', '1'], check=True)
        return np.fromfile(d + '/out', '<i4') >> (32 - bits)


def ladder(poor_bits, seed=3, upper=0.0):
    rng = np.random.default_rng(seed)
    w = 2.0 ** np.arange(24)
    w[:poor_bits] *= 1 + 0.5 * rng.standard_normal(poor_bits)
    w[poor_bits:] *= 1 + upper * rng.standard_normal(24 - poor_bits)
    return w


def convert(word, bits, weights):
    code = (word.astype(np.int64) << (24 - bits)) + 2 ** 23
    low = np.array([sum(w for b, w in enumerate(weights[:12]) if c >> b & 1) for c in range(4096)])
    high = np.array([sum(w for b, w in enumerate(weights[12:]) if c >> b & 1) for c in range(4096)])
    out = low[code & 4095] + high[code >> 12]
    return (out - 2 ** 23) / 2 ** 23


def analyse(y, k):
    """level of harmonics 2 to 9 and of the rest in 0-20 kHz, dBFS (sine = 0 dB); k N is a whole number"""
    # SOURCE: common | Hann window: a tone centred on a bin reaches exactly three bins
    amplitude = np.abs(np.fft.rfft((y - y.mean()) * np.hanning(N + 1)[:N])) * 4 / N
    bins = round(k * N) * np.arange(1, 10)
    harmonics = (amplitude[bins[1:]] ** 2).sum()
    for h in bins:
        amplitude[h - 2:h + 3] = 0
    low, high = int(20 / RATE * N), int(20e3 / RATE * N)
    return db(harmonics), db((amplitude[low:high] ** 2).sum() / 1.5)


if __name__ == '__main__':
    k = round(1000 / RATE * N) / N
    tone = lambda level: 10 ** (level / 20) * np.sin(2 * np.pi * k * np.arange(N))
    print('1. Tone at -120 dBFS, 705.6 kHz. Lowest 4 bits of the 24 wrong by 50 % (sigma), the rest exact. dBFS: harmonics 2-9 / noise 0-20 kHz')
    print('   (mean over 5 ladders)')
    for mode, bits in (('triangular', 24), ('triangular', 20), ('shelf-5', 20), ('shelf-9', 20), ('slope-15', 20), ('slope-15', 24)):
        w = words(tone(-120), mode, RATE, bits)
        r = np.array([analyse(convert(w, bits, ladder(4, s)), k) for s in range(5)])
        print('   %-10s %d bits   %7.1f / %7.1f' % (mode, bits, *db((10 ** (r / 10)).mean(0))))

    print('\n2. Finding the setting: slope-15, tone at -120 dBFS, harmonics 2-9 in dBFS against the number of bits (mean over 5 ladders)')
    print('   poor low bits   ' + ''.join('%8d' % b for b in range(16, 25)))
    for poor in (3, 5, 7):
        row = []
        for bits in range(16, 25):
            w = words(tone(-120), 'slope-15', RATE, bits)
            row.append(db(np.mean([10 ** (analyse(convert(w, bits, ladder(poor, s)), k)[0] / 10) for s in range(5)])))
        print('   %d (good to %d)   ' % (poor, 24 - poor) + ''.join('%8.1f' % v for v in row))

    print('\n3. What no setting repairs: upper bits off by 0.002 % (sigma), lowest 4 poor, tone at -20 dBFS: harmonics / noise')
    for mode, bits in (('triangular', 24), ('triangular', 20), ('slope-15', 20)):
        w = words(tone(-20), mode, RATE, bits)
        r = np.array([analyse(convert(w, bits, ladder(4, s, 2e-5)), k) for s in range(5)])
        print('   %-10s %d bits   %7.1f / %7.1f' % (mode, bits, *db((10 ** (r / 10)).mean(0))))
