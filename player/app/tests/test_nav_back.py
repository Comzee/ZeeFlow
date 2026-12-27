# SPDX-License-Identifier: MIT
"""desktop/nav.js and mobile/main.js: Back is there while a view loads, and what was still loading does
not come up after it. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

STATIC = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")

# A page without a browser. Requests whose path matches `hold` wait for release().
SCRIPT = r"""
const els = {};
const el = () => { const c = new Set(); return {
    style: {}, dataset: {}, innerHTML: '', textContent: '', value: '', hidden: false, disabled: false,
    classList: { add: (x) => c.add(x), remove: (x) => c.delete(x), contains: (x) => c.has(x),
                 toggle: (x, on) => { on ? c.add(x) : c.delete(x); } },
    querySelector: el, querySelectorAll: () => [], addEventListener() {}, setAttribute() {}, removeAttribute() {},
    animate() {}, appendChild() {}, focus() {}, blur() {}, closest: () => null,
}; };
const listeners = {};
globalThis.document = { hidden: false, getElementById: (id) => els[id] ??= el(), querySelector: el,
                        querySelectorAll: () => [], createElement: el, body: el(), documentElement: el(),
                        addEventListener: (type, fn) => { (listeners[type] ??= []).push(fn); } };
globalThis.window = globalThis;
globalThis.addEventListener = () => {};
globalThis.matchMedia = () => ({ matches: true, addEventListener() {} });
globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.requestAnimationFrame = (fn) => setTimeout(fn);
globalThis.EventSource = class { static CLOSED = 2; close() {} };
let hold = null;
let ok = true;
const waiting = [];
globalThis.fetch = (path, { signal } = {}) => new Promise((resolve, reject) => {
    signal?.addEventListener('abort', () => reject(signal.reason));
    const [, id, part] = /\/(?:album|artist)\/(\d+)\/?(\w*)/.exec(path) ?? [];
    const answer = part === 'review' ? { review: 'REVIEW' + id }
        : id ? { album: { id, name: 'ALBUM' + id, artist: 'X', artist_id: 1 }, tracks: [], name: 'ARTIST' + id } : {};
    const send = () => resolve({ ok, status: ok ? 200 : 503, json: async () => answer });
    if (hold?.test(path)) waiting.push(send); else send();
});
const settle = () => new Promise((resolve) => setTimeout(resolve, 5));
const release = () => { hold = null; for (const send of waiting.splice(0)) send(); return settle(); };
const page = await import(process.argv[2]);
const click = (action, id) => {
    const target = { closest: () => ({ dataset: { action, id }, tagName: 'DIV' }) };
    for (const fn of listeners.click) fn({ target, preventDefault() {} });
};
const out = [];
"""


def run_node(tmp_path, page: str, body: str):
    script = tmp_path / "t.mjs"
    script.write_text(SCRIPT + body + "\nconsole.log(JSON.stringify(out));\nprocess.exit(0);\n")
    args = ["node", str(script), (STATIC / page).as_uri()]
    return json.loads(subprocess.run(args, capture_output=True, text=True, check=True).stdout)


@pytest.mark.parametrize("view", ["openAlbum", "openArtist"])
def test_back_while_a_view_loads_stays_back(tmp_path, view):
    body = f"hold = /album|artist/; page.{view}(7); await settle(); page.goBack(); await release();"
    shown = run_node(tmp_path, "desktop/nav.js", body + "out.push(els['results-view'].innerHTML);")
    assert "Search for music" in shown[0]


@pytest.mark.parametrize(
    "view", ["openAlbum", "openArtist", "openPlaylist", "openMix", "openGenre"]
)
def test_a_view_that_loads_or_failed_has_a_back_link(tmp_path, view):
    body = (
        f"const show = () => out.push(els['results-view'].innerHTML); hold = /./; ok = false;"
        f"page.{view}('7', 'T'); await settle(); show(); await release(); show();"
    )
    loading, failed = run_node(tmp_path, "desktop/nav.js", body)
    assert "Loading" in loading
    assert 'data-action="back"' in loading
    assert "Failed to load" in failed
    assert 'data-action="back"' in failed


def test_back_while_a_phone_page_loads_drops_only_the_load(tmp_path):
    body = """
const show = () => out.push(els['screen-detail'].hidden ? 'origin' : els['detail-title'].textContent);
const backDuringLoad = async (id) => {
    hold = /tracks$/; click('open-album', id); await settle(); click('detail-back'); await release(); show();
};
await backDuringLoad('1');
click('open-album', '2'); await settle(); show();
await backDuringLoad('3');
click('detail-back'); show();
"""
    assert run_node(tmp_path, "mobile/main.js", body) == ["origin", "ALBUM2", "ALBUM2", "origin"]


@pytest.mark.parametrize(
    ("page", "section", "open_album", "back"),
    [
        ("desktop/nav.js", "album-review-section", "page.openAlbum", "page.goBack()"),
        (
            "mobile/main.js",
            "album-extras",
            "((id) => click('open-album', id))",
            "click('detail-back')",
        ),
    ],
)
def test_a_late_review_does_not_come_up_on_the_album_before(
    tmp_path, page, section, open_album, back
):
    body = (
        f"{open_album}('1'); await settle(); out.push(els['{section}'].innerHTML.includes('REVIEW1'));"
        f"els['{section}'].innerHTML = ''; hold = /similar/; {open_album}('2'); await settle();"
        f"{back}; await release(); out.push(els['{section}'].innerHTML);"
    )
    assert run_node(tmp_path, page, body) == [True, ""]
