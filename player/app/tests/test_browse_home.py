# SPDX-License-Identifier: MIT
"""Browse home: the user playlists row is expanded through view-all (paged until
an empty page, under a request cap) and pinned first. No network: the gateway
and the page items are faked."""

import logging
from types import SimpleNamespace

import pytest

from zeeflow_player import state
from zeeflow_player.tidal import gateway, service
from zeeflow_player.tidal.errors import Upstream

MODULE = "RECOMMENDED_USERS_PLAYLISTS"


def pl(n: int) -> dict:
    return {"type": "PLAYLIST", "data": {"uuid": f"u{n}", "title": f"P{n}"}}


def pls(lo: int, hi: int) -> list[dict]:
    return [pl(n) for n in range(lo, hi)]


class FakeViewAll:
    """gateway.v2_get stand-in: serves `pages` in order, one per request, and
    records each request's params. A page that is an Exception is raised."""

    def __init__(self, pages):
        self.pages = list(pages)
        self.calls: list[dict] = []

    def __call__(self, path, params=None, timeout=15):
        assert path == f"home/pages/{MODULE}/view-all"
        self.calls.append(dict(params or {}))
        if len(self.calls) > len(self.pages):
            return {"items": []}
        page = self.pages[len(self.calls) - 1]
        if isinstance(page, Exception):
            raise page
        return {"items": page}


@pytest.fixture
def view_all(monkeypatch):
    def install(pages):
        fake = FakeViewAll(pages)
        monkeypatch.setattr(gateway, "v2_get", fake)
        return fake

    return install


def uuids(items):
    return [i["data"]["uuid"] for i in items]


# --- view_all_items ---


def test_short_first_page_still_fetches_the_next(view_all):
    fake = view_all([pls(0, 49), pls(49, 100)])
    out = service.view_all_items(MODULE, limit=100)
    assert len(out) == 100
    assert [c["offset"] for c in fake.calls] == [0, 49]
    assert all(c["limit"] == service.VIEW_ALL_PAGE_SIZE for c in fake.calls)


def test_overlapping_pages_are_deduplicated(view_all):
    # page 2 starts at the raw offset 49 but repeats u45..u48 and the keyless/dataless items
    keyless = {"type": "DEEP_LINK"}
    dataless = {"type": "X", "data": None}
    fake = view_all([[*pls(0, 49)], [*pls(45, 60), keyless, dataless]])
    out = service.view_all_items(MODULE, limit=100)
    ids = uuids([i for i in out if i.get("data")])
    assert ids == [f"u{n}" for n in range(60)]
    assert keyless in out
    assert dataless in out
    assert len(fake.calls) == 3  # the empty page ends it


def test_id_is_the_key_when_there_is_no_uuid(view_all):
    a = {"type": "T", "data": {"id": 7}}
    view_all([[a, {"type": "T", "data": {"id": 7}}, {"type": "T", "data": {"id": 8}}]])
    assert len(service.view_all_items(MODULE)) == 2


def test_empty_page_stops(view_all):
    fake = view_all([pls(0, 10), [], pls(10, 20)])
    out = service.view_all_items(MODULE)
    assert len(out) == 10
    assert len(fake.calls) == 2


def test_page_with_nothing_new_stops(view_all):
    fake = view_all([pls(0, 50), pls(0, 50), pls(50, 100)])
    out = service.view_all_items(MODULE)
    assert len(out) == 50
    assert len(fake.calls) == 2


def test_request_cap_holds_when_every_page_is_new(view_all):
    pages = [pls(i * 10, i * 10 + 10) for i in range(20)]  # never full, never empty
    fake = view_all(pages)
    out = service.view_all_items(MODULE, limit=100)
    assert len(out) == 40
    assert len(fake.calls) == 100 // service.VIEW_ALL_PAGE_SIZE + 2 == 4


def test_error_on_page_two_keeps_page_one(view_all):
    fake = view_all([pls(0, 49), Upstream("boom")])
    out = service.view_all_items(MODULE)
    assert uuids(out) == [f"u{n}" for n in range(49)]
    assert len(fake.calls) == 2


def test_error_on_page_one_returns_nothing(view_all):
    view_all([Upstream("boom")])
    assert service.view_all_items(MODULE) == []


def test_limit_is_respected(view_all):
    fake = view_all([pls(0, 50), pls(50, 100)])
    out = service.view_all_items(MODULE, limit=60)
    assert len(out) == 60
    assert len(fake.calls) == 2


def test_limit_reached_stops_requesting(view_all):
    fake = view_all([pls(0, 50), pls(50, 100), pls(100, 150)])
    assert len(service.view_all_items(MODULE, limit=100)) == 100
    assert len(fake.calls) == 2


def test_log_line_has_counts_only(view_all, caplog):
    view_all([pls(0, 49), pls(49, 99), pls(99, 102)])
    with caplog.at_level(logging.INFO, logger=service.log.name):
        service.view_all_items(MODULE)
    msgs = [r.getMessage() for r in caplog.records]
    assert f"view-all {MODULE}: pages=[49, 50, 3] kept=100" in msgs


# --- browse_home ---


def cat(title, module_id, ids):
    return SimpleNamespace(
        title=title, module_id=module_id, items=[SimpleNamespace(id=i) for i in ids]
    )


@pytest.fixture
def home(monkeypatch):
    def install(categories):
        page = SimpleNamespace(categories=categories)
        monkeypatch.setattr(gateway, "session", lambda: SimpleNamespace(home=lambda: page))
        monkeypatch.setattr(gateway, "call", lambda fn, *a, **k: fn(*a, **k))

    monkeypatch.setattr(
        service, "_classify_item", lambda item: {"id": item.id, "type": "album", "name": item.id}
    )
    state.cache_pop("browse_home")
    yield install
    state.cache_pop("browse_home")


FEED = [
    cat("Shortcuts", "SHORTCUT_LIST", ["s1"]),
    cat("Recently played", "HISTORY", ["a1"]),
    cat("Albums you'll enjoy", "ALBUMS", ["a2", "a3"]),
    cat("User playlists you'll love", MODULE, ["inline1", "inline2"]),
    cat("Recommended new tracks", "TRACKS", ["t1"]),
]


def test_user_playlists_category_goes_first_others_keep_order(home, view_all):
    home(FEED)
    fake = view_all([pls(0, 49), pls(49, 100)])
    result = service.browse_home()
    titles = [c["title"] for c in result["categories"]]
    assert titles == [
        "User playlists you'll love",
        "Recently played",
        "Albums you'll enjoy",
        "Recommended new tracks",
    ]
    first = result["categories"][0]
    assert len(first["items"]) == 100
    assert {i["type"] for i in first["items"]} == {"playlist"}
    assert first["items"][0]["id"] == "u0"
    assert [i["id"] for i in result["categories"][2]["items"]] == ["a2", "a3"]
    assert len(fake.calls) == 2


def test_feed_without_the_module_is_unchanged_and_makes_no_view_all(home, view_all):
    home([c for c in FEED if c.module_id != MODULE])
    fake = view_all([])
    result = service.browse_home()
    assert [c["title"] for c in result["categories"]] == [
        "Recently played",
        "Albums you'll enjoy",
        "Recommended new tracks",
    ]
    assert fake.calls == []


def test_empty_expansion_keeps_the_inline_items(home, view_all):
    home(FEED)
    view_all([[]])
    result = service.browse_home()
    first = result["categories"][0]
    assert first["title"] == "User playlists you'll love"
    assert [i["id"] for i in first["items"]] == ["inline1", "inline2"]


def test_failed_expansion_keeps_the_inline_items(home, view_all):
    home(FEED)
    view_all([Upstream("boom")])
    first = service.browse_home()["categories"][0]
    assert [i["id"] for i in first["items"]] == ["inline1", "inline2"]


def test_raising_expansion_keeps_the_inline_items(home, monkeypatch):
    home(FEED)

    def boom(*a, **k):
        raise RuntimeError("x")

    monkeypatch.setattr(service, "view_all_items", boom)
    first = service.browse_home()["categories"][0]
    assert [i["id"] for i in first["items"]] == ["inline1", "inline2"]


def test_result_is_cached(home, view_all):
    home(FEED)
    fake = view_all([pls(0, 5)])
    a = service.browse_home()
    b = service.browse_home()
    assert a is b
    assert len(fake.calls) == 2


def test_log_kept_counts_the_playlists_browse_shows(home, view_all, caplog):
    home(FEED)
    view_all([[pl(0), {"type": "DEEP_LINK", "data": {"id": "x"}}, {"type": "DEEP_LINK"}]])
    with caplog.at_level(logging.INFO, logger=service.log.name):
        first = service.browse_home()["categories"][0]
    assert len(first["items"]) == 1
    msgs = [r.getMessage() for r in caplog.records if r.getMessage().startswith("view-all")]
    assert msgs == [f"view-all {MODULE}: pages=[3, 0] kept=1"]
