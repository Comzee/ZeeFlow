#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Draws the chain on the front page, for GitHub's light and dark theme: python3 chain.py"""
from pathlib import Path

THEMES = {
    "dark": dict(card="#1d1b18", edge="#3c3731", title="#f1ebe4", text="#aea69d", accent="#fdc57e", hole="#1d1b18"),
    "light": dict(card="#fbf8f4", edge="#ddd3c6", title="#26231f", text="#6b6259", accent="#a8651c", hole="#fbf8f4"),
}
FONT = "'Plus Jakarta Sans','Segoe UI',system-ui,-apple-system,'Helvetica Neue',Arial,sans-serif"
CARDS = [
    (10, "PLAYER", ["library, queue, web page", "streaming, UPnP"], "any computer or NAS"),
    (310, "HOST", ["filters, noise shaping", "volume, correction"], "a clean PC or VM"),
    (610, "TARGET", ["on time, every time", "small, silent, calm"], "a Raspberry Pi or mini PC"),
]
W, TOP, H = 220, 14, 142


def draw(c):
    out = []
    y = TOP + H / 2
    # Player to host: one file. Host to target: one short burst every 100 ms. Target to DAC: an even stream.
    out.append(f'<path d="M230 {y}H310" stroke="{c["accent"]}" stroke-width="2.5" stroke-linecap="round"/>')
    out += [f'<path d="M{x} {y}h10" stroke="{c["accent"]}" stroke-width="6" stroke-linecap="round"/>' for x in (541, 565, 589)]
    out += [f'<circle cx="{x}" cy="{y}" r="1.9" fill="{c["accent"]}"/>' for x in range(839, 878, 8)]
    for x, label in ((270, "file"), (570, "ZeeFlow")):
        out.append(f'<text x="{x}" y="{y - 14}" text-anchor="middle" font-size="12" fill="{c["text"]}">{label}</text>')
    for x, name, lines, runs in CARDS:
        out.append(f'<rect x="{x}" y="{TOP}" width="{W}" height="{H}" rx="14" fill="{c["card"]}" stroke="{c["edge"]}"/>')
        out.append(f'<text x="{x + 20}" y="{TOP + 36}" font-size="16" font-weight="700" letter-spacing="1.5" fill="{c["title"]}">{name}</text>')
        for i, line in enumerate(lines):
            out.append(f'<text x="{x + 20}" y="{TOP + 62 + 20 * i}" font-size="14" fill="{c["text"]}">{line}</text>')
        out.append(f'<text x="{x + 20}" y="{TOP + 120}" font-size="13" font-weight="600" fill="{c["accent"]}">{runs}</text>')
    out.append(f'<circle cx="915" cy="{y}" r="31" fill="{c["card"]}" stroke="{c["accent"]}" stroke-width="2.5"/>')
    out.append(f'<text x="915" y="{y + 5}" text-anchor="middle" font-size="14" font-weight="700" letter-spacing="1" fill="{c["title"]}">DAC</text>')
    body = "\n".join(out)
    return (f'<!-- SPDX-License-Identifier: MIT. Drawn by chain.py -->\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 956 170" role="img" '
            f'aria-label="Player, then host, then target, then DAC" font-family="{FONT}">\n{body}\n</svg>\n')


for name, colours in THEMES.items():
    Path(__file__).with_name(f"chain-{name}.svg").write_text(draw(colours), encoding="utf-8")
