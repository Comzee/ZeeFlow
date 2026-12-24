#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The random generator, written again in Python integers, and two checks.  python3 generator.py

SOURCE: public | Blackman and Vigna 2021, Fig. 4, https://arxiv.org/abs/1805.01407, xoshiro256++"""
M = 2 ** 64 - 1
rotl = lambda x, k: (x << k | x >> (64 - k)) & M


def advance(s):
    t = s[1] << 17 & M
    s[2] ^= s[0]; s[3] ^= s[1]; s[1] ^= s[2]; s[0] ^= s[3]; s[2] ^= t; s[3] = rotl(s[3], 45)


def draw(s):
    out = (rotl((s[0] + s[3]) & M, 23) + s[0]) & M
    advance(s)
    return out


def split_mix(seed):
    state = []
    for i in range(1, 5):
        z = (seed + i * 0x9e3779b97f4a7c15) & M
        z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9 & M
        z = (z ^ z >> 27) * 0x94d049bb133111eb & M
        state.append(z ^ z >> 31)
    return state


# The state step is linear over GF(2). A 256-bit state is one integer; a matrix is the list of the images of the 256 unit vectors.
pack = lambda s: s[0] | s[1] << 64 | s[2] << 128 | s[3] << 192
unpack = lambda v: [v >> 64 * i & M for i in range(4)]


def apply(matrix, v):
    out = 0
    while v:
        low = v & -v
        out ^= matrix[low.bit_length() - 1]
        v ^= low
    return out


def step_matrix():
    columns = []
    for i in range(256):
        s = unpack(1 << i)
        advance(s)
        columns.append(pack(s))
    return columns


_leap = None


def jump(s):
    """2^128 steps, by squaring the step matrix 128 times: no constant from anywhere."""
    global _leap
    if _leap is None:
        _leap = step_matrix()
        for _ in range(128):
            _leap = [apply(_leap, c) for c in _leap]
    return unpack(apply(_leap, pack(s)))


def stream(seed, channel):
    s = split_mix(seed)
    for _ in range(channel):
        s = jump(s)
    return s


if __name__ == '__main__':
    s = [1, 2, 3, 4]
    print('state 1, 2, 3, 4 gives', [draw(s) for _ in range(5)])
    # the constants of src/dither.rs, applied as the published jump function does
    J = [0x180ec6d33cfd0aba, 0xd5a61266f0c9392c, 0xa9582618e03fc9aa, 0x39abdc4529b1661c]
    start = split_mix(1)
    s, total = list(start), 0
    for i in range(256):
        if J[i // 64] >> (i % 64) & 1:
            total ^= pack(s)
        advance(s)
    print('jump constants equal 2^128 single steps:', unpack(total) == jump(start))
