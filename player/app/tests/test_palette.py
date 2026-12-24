# SPDX-License-Identifier: MIT
"""tokens.css is the only place a colour is written, so both shells follow it."""

import re
from pathlib import Path

STATIC = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static"
COLOUR = re.compile(r"#[0-9a-fA-F]{3,8}\b|%23[0-9a-fA-F]{3,8}\b|rgba?\(")
SHADOW_BLACK = re.compile(r"rgba\(0,\s*0,\s*0,")


def _token(name: str) -> str:
    m = re.search(rf"--{name}:\s*(#[0-9a-fA-F]{{6}})\b", (STATIC / "tokens.css").read_text())
    assert m, f"--{name} not found in tokens.css"
    return m.group(1).lower()


def test_shells_hold_no_palette_literals():
    # Pure-black shadows are not palette colours; everything else is a token.
    for name in ("style.css", "mobile.css", "dialogs.css"):
        for n, line in enumerate((STATIC / name).read_text().splitlines(), 1):
            rest = SHADOW_BLACK.sub("", line)
            assert not COLOUR.search(rest), f"{name}:{n} hard-codes a colour: {line.strip()}"


def test_frontend_js_holds_no_colour():
    for path in (STATIC / "core").glob("*.js"):
        text = path.read_text()
        assert not re.search(r"%23[0-9a-fA-F]{3,8}\b|#[0-9a-fA-F]{6}\b", text), (
            f"{path.name} carries a colour"
        )


def test_art_note_stroke_mirrors_text3():
    m = re.search(
        r"--art-note:.*?stroke='%23([0-9a-fA-F]{6})'", (STATIC / "tokens.css").read_text()
    )
    assert m, "--art-note not found"
    assert "#" + m.group(1).lower() == _token("text3")


def test_mobile_theme_color_is_bg():
    m = re.search(
        r'name="theme-color" content="(#[0-9a-fA-F]{6})"', (STATIC / "mobile.html").read_text()
    )
    assert m
    assert m.group(1).lower() == _token("bg")


def test_every_icon_exists_and_says_where_it_is_from():
    names = set(re.findall(r"/static/icons/svg/([a-z-]+)\.svg", (STATIC / "icons.css").read_text()))
    files = {p.stem: p.read_text() for p in (STATIC / "icons" / "svg").glob("*.svg")}
    assert names == set(files)
    for name, text in files.items():
        assert "From Feather" in text or "Drawn for ZeeFlow" in text, name


def test_pages_name_no_other_host():
    for path in STATIC.rglob("*"):
        if path.suffix in {".js", ".css", ".html", ".svg"}:
            urls = re.findall(r"https?://(?!www\.w3\.org/)[^\s'\"]+", path.read_text())
            assert not urls, f"{path.name}: {urls}"
