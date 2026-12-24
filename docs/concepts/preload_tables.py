#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The arithmetic behind ram-preload.md. Standard library only.

  python3 preload_tables.py            print the tables
  python3 preload_tables.py --check    also test the start rule against a simulated load with a stall in the worst place

Units: MB and GB are decimal (10^6, 10^9 bytes); a board's "GB" of RAM is binary (GiB, 2^30 bytes).
"""
import sys

# name, frames per second, bytes per stereo frame
PCM = [
    ("44.1k / 16", 44100, 4), ("44.1k / 24", 44100, 6), ("96k / 24", 96000, 6), ("192k / 24", 192000, 6),
    ("44.1k / 32", 44100, 8), ("192k / 32", 192000, 8), ("352.8k / 32", 352800, 8), ("384k / 32", 384000, 8),
    ("705.6k / 24", 705600, 6), ("705.6k / 32", 705600, 8), ("768k / 24", 768000, 6), ("768k / 32", 768000, 8),
]
DSD = [(f"DSD{n}", 44100 * n * 2 / 8, 1) for n in (64, 128, 256, 512, 1024)]   # one bit per channel, two channels
FORMATS = [(n, r * b) for n, r, b in PCM + DSD]                               # name, bytes per second

# TCP payload share of an Ethernet frame: 1448 bytes of 1538 (MTU 1500, TCP timestamps, preamble, header, CRC, gap)
TCP = 1448 / 1538
# bytes per second of audio that arrive
LINKS = [("100 Mbit line", 100e6 / 8 * TCP), ("300 Mbit (USB 2.0 Ethernet)", 300e6 / 8 * TCP),
         ("70 MB/s (our CM4)", 70e6), ("1 Gbit line", 1e9 / 8 * TCP)]
RESERVE = 0.5 * 2**30      # kept for the system: a small image that runs from RAM; a desktop system needs more


def start_after(track_s, speed, stall_s=0.0):
    """Seconds of audio that must be in RAM before play may start.
    speed: loading speed as a multiple of real time; stall_s: the longest stop of the loading to survive."""
    return min(track_s, max(stall_s, track_s - speed * (track_s - stall_s)))


def runs_dry(track_s, speed, stall_s, loaded_s, stall_at, dt=0.05):
    t = 0.0
    while t < track_s:
        got = min(track_s, loaded_s + speed * (t - min(max(t - stall_at, 0.0), stall_s)))
        if got + 1e-9 < t:
            return True
        t += dt
    return False


def tables():
    five = 300
    print("| Format, stereo | MB/s | MB per minute | Minutes per GB | " + " | ".join(n for n, _ in LINKS) + " |")
    print("| --- " * (4 + len(LINKS)) + "|")
    for name, bps in FORMATS:
        cells = [f"{five * bps / s:.1f} s" if s > bps else f"{five * bps / s:.0f} s (slower than real time)" for _, s in LINKS]
        print(f"| {name} | {bps/1e6:.3f} | {bps*60/1e6:,.1f} | {1e9/bps/60:.1f} | " + " | ".join(cells) + " |")
    print("\nlinks, MB/s of audio:", ", ".join(f"{n} {s/1e6:.1f}" for n, s in LINKS))

    print("\n| Format, stereo | " + " | ".join(f"{g} GB board" for g in (1, 2, 4, 8)) + " |")
    print("| --- " * 5 + "|")
    for name, bps in FORMATS:
        print(f"| {name} | " + " | ".join(f"{(g * 2**30 - RESERVE) / bps / 60:,.1f} min" for g in (1, 2, 4, 8)) + " |")

    print("\nstart rule, 5 minute track:")
    for label, speed, stall in (("768k/32 at 70 MB/s", 70e6 / 6.144e6, 5), ("768k/32 at 100 Mbit", LINKS[0][1] / 6.144e6, 5),
                                ("768k/32 at 8 MB/s", 8e6 / 6.144e6, 5), ("DSP at 0.95x", 0.95, 5), ("DSP at 0.5x", 0.5, 5)):
        need = start_after(five, speed, stall)
        print(f"  {label}: speed {speed:.2f}x, start with {need:.1f} s of audio loaded, reached after {need/speed:.1f} s, all loaded after {five/speed:.0f} s")

    board = 4 * 2**30 - RESERVE
    half, bps = board / 2, 6.144e6
    play, load = half / bps, half / 70e6
    print(f"\nsliding window, 4 GB board, 768k/32: holds {board/bps/60:.1f} min; half of it plays {play:.0f} s, reloads in {load:.0f} s"
          f" at 70 MB/s: network silent {100 * (1 - load / play):.0f} % of the time")
    print(f"a 2 s gap at 70 MB/s carries {2 * 70:.0f} MB: {140e6/176400/60:.1f} min of 44.1k/16, {140e6/6.144e6:.0f} s of 768k/32")
    print(f"v1 request limit at 768k: {3 * 76800} frames = {3 * 76800 * 8 / 1e6:.2f} MB, {five * 10 // 3} requests for 5 min;"
          f" a u32 frame count holds {2**32 / 768000 / 60:.0f} min at 768k")


def check():
    n = 0
    for track in (60.0, 300.0):
        for speed in (0.5, 0.8, 0.95, 1.0, 1.3, 2.0, 10.0):
            for stall in (0.0, 2.0, 10.0):
                need = start_after(track, speed, stall)
                spots = [track * k / 40 for k in range(41)]
                assert not any(runs_dry(track, speed, stall, need, s) for s in spots), (track, speed, stall)
                if 0.5 < need < track:      # and it is not too careful: half a second less runs dry somewhere
                    assert any(runs_dry(track, speed, stall, need - 0.5, s) for s in spots), (track, speed, stall)
                n += 1
    print(f"\nstart rule: {n} cases, never dry with the stall in any of 41 places; dry with 0.5 s less")


tables()
if "--check" in sys.argv:
    check()
