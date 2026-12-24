# SPDX-License-Identifier: MIT
"""Stream store (streamstore.py): fetch, make a plain FLAC, cache atomically.

Offline: a fake resolver returns StreamSource-like objects whose URLs map to
byte blobs, a fake fetch writes those blobs. Tests that need a real ffmpeg
build a one-second tone with it and are skipped when ffmpeg is missing.
"""

import os
import shutil
import subprocess
import threading
import time
from types import SimpleNamespace

import pytest

from zeeflow_player import state, streamstore
from zeeflow_player.streamstore import StreamStore

FFMPEG = shutil.which("ffmpeg")
FFPROBE = shutil.which("ffprobe")
needs_ffmpeg = pytest.mark.skipif(not (FFMPEG and FFPROBE), reason="ffmpeg/ffprobe not installed")


def _tone(tmp_path, name, args):
    out = os.path.join(str(tmp_path), name)
    subprocess.run(
        [
            FFMPEG,
            "-nostdin",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1:sample_rate=44100",
            *args,
            out,
        ],
        check=True,
    )
    return out


def _probe_codec(path):
    res = subprocess.run(
        [
            FFPROBE,
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "default=nw=1:nk=1",
            path,
        ],
        capture_output=True,
        check=True,
    )
    return res.stdout.decode().strip()


def _read(path):
    with open(path, "rb") as f:
        return f.read()


def _split(data, n):
    step = max(1, len(data) // n)
    parts = [data[i : i + step] for i in range(0, len(data), step)]
    return parts


class FakeCDN:
    """URL -> bytes; the fetch callable the store gets. `fail` holds URLs that
    raise once (an expired signed URL)."""

    def __init__(self):
        self.blobs = {}
        self.fail = set()
        self.calls = []
        self.lock = threading.Lock()
        self.gate = None  # threading.Event the fetch waits on, if set

    def add(self, prefix, parts):
        urls = []
        for i, p in enumerate(parts):
            u = f"https://cdn.example/{prefix}/{i}"
            self.blobs[u] = p
            urls.append(u)
        return urls

    def __call__(self, url, out):
        with self.lock:
            self.calls.append(url)
        if self.gate is not None:
            assert self.gate.wait(5)
        if url in self.fail:
            raise RuntimeError("403 Forbidden")
        out.write(self.blobs[url])


class FakeResolver:
    def __init__(self, sources):
        self.sources = list(sources)  # returned in turn; the last one repeats
        self.calls = []
        self.lock = threading.Lock()

    def __call__(self, track_id):
        with self.lock:
            self.calls.append(track_id)
            i = min(len(self.calls) - 1, len(self.sources) - 1)
            return self.sources[i]


def _src(urls, codec="flac", kind="dash"):
    return SimpleNamespace(urls=urls, codec=codec, kind=kind, bit_depth=24, sample_rate=44100)


def _store(tmp_path, resolver, cdn, **kw):
    return StreamStore(
        cache_dir=str(tmp_path / "cache"),
        resolve=resolver,
        fetch=cdn,
        ffmpeg=FFMPEG or "ffmpeg",
        retry_delay=0,
        **kw,
    )


# ---- Tidal tracks ------------------------------------------------------------


@needs_ffmpeg
def test_dash_flac_is_remuxed_to_plain_flac(tmp_path):
    mp4 = _tone(
        tmp_path,
        "dash.mp4",
        [
            "-c:a",
            "flac",
            "-strict",
            "-2",
            "-f",
            "mp4",
            "-movflags",
            "frag_keyframe+empty_moov+default_base_moof",
        ],
    )
    cdn = FakeCDN()
    urls = cdn.add("dash", _split(_read(mp4), 7))
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)

    path = store.ensure({"id": 101, "source": "tidal"})

    assert path == store.path(101)
    assert _read(path)[:4] == b"fLaC"
    assert _probe_codec(path) == "flac"
    assert cdn.calls
    assert set(cdn.calls) == set(urls)
    assert store.has(101)
    assert store.ids() == {101}
    # only <id>.flac is left in the cache: no work dir, no part files
    assert os.listdir(store.cache_dir) == ["101.flac"]


@needs_ffmpeg
def test_body_already_flac_is_used_as_it_is(tmp_path):
    flac = _tone(tmp_path, "tone.flac", ["-c:a", "flac"])
    data = _read(flac)
    cdn = FakeCDN()
    urls = cdn.add("bts", [data])
    store = _store(tmp_path, FakeResolver([_src(urls, kind="bts")]), cdn)

    path = store.ensure({"id": 202})

    assert _read(path) == data  # byte-identical: no ffmpeg pass


def test_flac_passthrough_runs_no_ffmpeg(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("bts", [b"fLaC" + b"\x00" * 100, b"\x01" * 50])
    store = StreamStore(
        cache_dir=str(tmp_path / "c"),
        resolve=FakeResolver([_src(urls, kind="bts")]),
        fetch=cdn,
        ffmpeg="/nonexistent/ffmpeg",
        retry_delay=0,
    )
    path = store.ensure({"id": 7})
    assert _read(path) == b"fLaC" + b"\x00" * 100 + b"\x01" * 50


@needs_ffmpeg
def test_aac_fallback_is_transcoded_to_flac(tmp_path):
    m4a = _tone(tmp_path, "aac.mp4", ["-c:a", "aac", "-f", "mp4"])
    cdn = FakeCDN()
    urls = cdn.add("aac", [_read(m4a)])
    store = _store(tmp_path, FakeResolver([_src(urls, codec="mp4a.40.2", kind="bts")]), cdn)

    path = store.ensure({"id": 303})

    assert _read(path)[:4] == b"fLaC"
    assert _probe_codec(path) == "flac"


def test_failed_download_retries_once_with_a_fresh_resolve(tmp_path):
    cdn = FakeCDN()
    stale = cdn.add("stale", [b"fLaC", b"aaaa"])
    fresh = cdn.add("fresh", [b"fLaC", b"bbbb"])
    cdn.fail.add(stale[1])
    resolver = FakeResolver([_src(stale), _src(fresh)])
    store = _store(tmp_path, resolver, cdn)

    path = store.ensure({"id": 404})

    assert resolver.calls == [404, 404]
    assert _read(path) == b"fLaCbbbb"


def test_second_failure_raises_and_leaves_nothing(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("bad", [b"fLaC", b"x"])
    cdn.fail.add(urls[1])
    resolver = FakeResolver([_src(urls)])
    store = _store(tmp_path, resolver, cdn)

    with pytest.raises(streamstore.FetchError):
        store.ensure({"id": 405})

    assert resolver.calls == [405, 405]  # exactly one retry
    assert not store.has(405)
    assert os.listdir(store.cache_dir) == []


def test_ensure_is_idempotent_and_does_not_resolve_again(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("x", [b"fLaC1234"])
    resolver = FakeResolver([_src(urls)])
    store = _store(tmp_path, resolver, cdn)
    store.ensure({"id": 5})
    store.ensure({"id": 5})
    assert resolver.calls == [5]


def test_ensure_is_serialized_per_track(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("s", [b"fLaC", b"zz"])
    resolver = FakeResolver([_src(urls)])
    store = _store(tmp_path, resolver, cdn)
    cdn.gate = threading.Event()
    results, errors = [], []

    def run():
        try:
            results.append(store.ensure({"id": 9}))
        except Exception as e:  # pragma: no cover - surfaced by the assert
            errors.append(e)

    threads = [threading.Thread(target=run) for _ in range(4)]
    for t in threads:
        t.start()
    time.sleep(0.1)
    cdn.gate.set()
    for t in threads:
        t.join(5)

    assert not errors
    assert resolver.calls == [9]  # one resolve, one download
    assert len(cdn.calls) == 2
    assert len(results) == 4
    assert len(set(results)) == 1


def test_different_tracks_run_in_parallel(tmp_path):
    cdn = FakeCDN()
    a = cdn.add("a", [b"fLaCa"])
    b = cdn.add("b", [b"fLaCb"])
    srcs = {1: _src(a), 2: _src(b)}
    both_in = threading.Barrier(2, timeout=5)

    def resolver(tid):
        both_in.wait()  # deadlocks (BrokenBarrierError) if serialized
        return srcs[tid]

    store = _store(tmp_path, resolver, cdn)
    errs = []

    def run(tid):
        try:
            store.ensure({"id": tid})
        except Exception as e:
            errs.append(e)

    ts = [threading.Thread(target=run, args=(i,)) for i in (1, 2)]
    for t in ts:
        t.start()
    for t in ts:
        t.join(10)
    assert not errs
    assert store.ids() == {1, 2}


def test_download_pool_is_at_most_four(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("p", [b"fLaC"] + [b"x"] * 20)
    active, peak = [0], [0]
    lock = threading.Lock()

    def fetch(url, out):
        with lock:
            active[0] += 1
            peak[0] = max(peak[0], active[0])
        time.sleep(0.01)
        out.write(cdn.blobs[url])
        with lock:
            active[0] -= 1

    store = _store(tmp_path, FakeResolver([_src(urls)]), fetch)
    path = store.ensure({"id": 11})
    assert 1 <= peak[0] <= 4
    assert _read(path) == b"fLaC" + b"x" * 20  # joined in URL order


def test_half_written_file_is_never_visible(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("h", [b"fLaC", b"tail"])
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    cdn.gate = threading.Event()
    t = threading.Thread(target=store.ensure, args=({"id": 12},))
    t.start()
    try:
        deadline = time.monotonic() + 5
        while not cdn.calls and time.monotonic() < deadline:
            time.sleep(0.01)
        assert cdn.calls  # the build is under way
        assert not store.has(12)
        assert store.ids() == set()
        assert not os.path.exists(store.path(12))
        assert all(n.startswith(".work-") for n in os.listdir(store.cache_dir))
    finally:
        cdn.gate.set()
        t.join(5)
    assert store.has(12)


@needs_ffmpeg
def test_failed_remux_leaves_nothing(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("junk", [b"this is not an mp4 at all" * 10])
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    with pytest.raises(RuntimeError):
        store.ensure({"id": 13})
    assert not store.has(13)
    assert os.listdir(store.cache_dir) == []


def test_evict_and_clear(tmp_path):
    cdn = FakeCDN()
    store = _store(tmp_path, lambda tid: _src(cdn.add(str(tid), [b"fLaC%d" % tid])), cdn)
    for tid in (1, 2, 3):
        store.ensure({"id": tid})
    assert store.ids() == {1, 2, 3}
    assert store.evict(2) is True
    assert store.evict(2) is False
    assert store.ids() == {1, 3}
    assert store.clear() == 2
    assert store.ids() == set()


def test_invalid_ids_are_refused(tmp_path):
    store = _store(tmp_path, FakeResolver([_src(["u"])]), FakeCDN())
    for bad in (0, -1, "1/../2", "abc", 10**12):
        with pytest.raises(ValueError):
            store.ensure({"id": bad})
        assert store.has(bad) is False


def test_stale_work_dirs_are_swept_and_ignored(tmp_path):
    cache = tmp_path / "cache"
    (cache / ".work-5-abc").mkdir(parents=True)
    (cache / "5.flac.part").write_bytes(b"x")
    store = StreamStore(cache_dir=str(cache), resolve=lambda t: None, fetch=FakeCDN())
    assert not (cache / ".work-5-abc").exists()
    assert store.ids() == set()


def test_the_setting_is_the_default_cache_dir(tmp_path, monkeypatch):
    monkeypatch.setattr(streamstore.config, "STREAM_CACHE_DIR", str(tmp_path / "from-setting"))
    store = StreamStore(resolve=lambda t: None, fetch=FakeCDN())
    assert store.cache_dir == str(tmp_path / "from-setting")
    assert os.path.isdir(store.cache_dir)


# ---- local tracks ------------------------------------------------------------


@pytest.fixture
def music(tmp_path, monkeypatch):
    root = os.path.realpath(str(tmp_path / "music"))
    os.makedirs(os.path.join(root, "Artist", "Album"))
    monkeypatch.setattr(state, "MUSIC_ROOT", root)
    return root


def _no_resolve(tid):
    raise AssertionError("a local track must never resolve a Tidal manifest")


def test_local_flac_is_copied(tmp_path, music):
    data = b"fLaC" + os.urandom(2000)
    with open(os.path.join(music, "Artist", "Album", "01 Song.flac"), "wb") as f:
        f.write(data)
    store = _store(tmp_path, _no_resolve, FakeCDN())
    path = store.ensure({"id": 77, "source": "local", "file_path": "Artist/Album/01 Song.flac"})
    assert _read(path) == data


@needs_ffmpeg
def test_local_other_format_is_transcoded(tmp_path, music):
    src = _tone(tmp_path, "tone.wav", ["-c:a", "pcm_s16le"])
    shutil.copy(src, os.path.join(music, "Artist", "Album", "02 Song.wav"))
    store = _store(tmp_path, _no_resolve, FakeCDN())
    path = store.ensure({"id": 78, "source": "local", "file_path": "Artist/Album/02 Song.wav"})
    assert _read(path)[:4] == b"fLaC"
    assert _probe_codec(path) == "flac"


@needs_ffmpeg
def test_local_flac_extension_that_lies_is_transcoded(tmp_path, music):
    src = _tone(tmp_path, "tone.wav", ["-c:a", "pcm_s16le"])
    shutil.copy(src, os.path.join(music, "Artist", "Album", "03 Liar.flac"))
    store = _store(tmp_path, _no_resolve, FakeCDN())
    path = store.ensure({"id": 79, "source": "local", "file_path": "Artist/Album/03 Liar.flac"})
    assert _read(path)[:4] == b"fLaC"


@pytest.mark.parametrize(
    "rel",
    [
        "../outside.flac",
        "Artist/../../outside.flac",
        "/etc/passwd",
        "",
        "Artist/Album/x.flac\n",
        "Artist/link.flac",  # symlink pointing outside the root
    ],
)
def test_unsafe_local_path_is_refused(tmp_path, music, rel):
    outside = tmp_path / "outside.flac"
    outside.write_bytes(b"fLaC secret")
    os.symlink(str(outside), os.path.join(music, "Artist", "link.flac"))
    store = _store(tmp_path, _no_resolve, FakeCDN())
    with pytest.raises(RuntimeError, match="unsafe"):
        store.ensure({"id": 80, "source": "local", "file_path": rel})
    assert not store.has(80)
    assert os.listdir(store.cache_dir) == []


def test_missing_local_file_raises(tmp_path, music):
    store = _store(tmp_path, _no_resolve, FakeCDN())
    with pytest.raises(RuntimeError, match="not found"):
        store.ensure({"id": 81, "source": "local", "file_path": "Artist/none.flac"})
    assert os.listdir(store.cache_dir) == []


def test_ensure_async_reports(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("a", [b"fLaC"])
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    done = threading.Event()
    got = []

    def cb(ok, err):
        got.append((ok, err))
        done.set()

    store.ensure_async({"id": 90}, cb)
    assert done.wait(5)
    assert got == [(True, None)]


# ---- cancelled and repeated builds --------------------------------------------


def test_empty_part_is_a_failed_download_and_retries(tmp_path):
    cdn = FakeCDN()
    stale = cdn.add("stale", [b"fLaC", b"", b"cccc"])  # one segment came back empty
    fresh = cdn.add("fresh", [b"fLaC", b"bbbb", b"cccc"])
    resolver = FakeResolver([_src(stale), _src(fresh)])
    store = _store(tmp_path, resolver, cdn)

    path = store.ensure({"id": 501})

    assert resolver.calls == [501, 501]
    assert _read(path) == b"fLaCbbbbcccc"


def test_empty_part_twice_raises(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("e", [b"fLaC", b""])
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    with pytest.raises(streamstore.FetchError, match="empty part"):
        store.ensure({"id": 502})
    assert os.listdir(store.cache_dir) == []


def test_clear_invalidates_a_build_under_way(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("c", [b"fLaC", b"zz"])
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    cdn.gate = threading.Event()
    errs = []

    def run():
        try:
            store.ensure({"id": 503})
        except Exception as e:
            errs.append(e)

    t = threading.Thread(target=run)
    t.start()
    deadline = time.monotonic() + 5
    while not cdn.calls and time.monotonic() < deadline:
        time.sleep(0.01)
    assert cdn.calls
    store.clear()
    cdn.gate.set()
    t.join(5)

    assert errs
    assert "cleared" in str(errs[0])
    assert not store.has(503)
    assert os.listdir(store.cache_dir) == []
    # a build started after the clear publishes normally
    cdn.gate = None
    store.ensure({"id": 503})
    assert store.has(503)


def test_signed_url_never_reaches_errors_or_logs(tmp_path, caplog):
    import requests

    secret = "https://cdn.example/track.flac?token=SIGNED-SECRET"

    def fetch(url, out):
        resp = requests.Response()
        resp.status_code = 403
        resp.url = url
        raise requests.HTTPError(f"403 Client Error: Forbidden for url: {url}", response=resp)

    store = _store(tmp_path, FakeResolver([_src([secret])]), fetch)
    with caplog.at_level("DEBUG", logger="zeeflow_player.streamstore"):
        with pytest.raises(streamstore.FetchError) as ei:
            store.ensure({"id": 504})
    assert "HTTP 403" in str(ei.value)
    chain, e = [], ei.value
    while e is not None:
        chain.append(repr(e))
        e = e.__cause__ or e.__context__
    assert "SIGNED-SECRET" not in " ".join(chain)
    assert "SIGNED-SECRET" not in caplog.text

    got = []
    done = threading.Event()
    store.ensure_async({"id": 504}, lambda ok, err: (got.append(err), done.set()))
    assert done.wait(5)
    assert "SIGNED-SECRET" not in got[0]


def test_cdn_limit_is_shared_across_tracks(tmp_path):
    cdn = FakeCDN()
    srcs = {
        1: _src(cdn.add("a", [b"fLaC"] + [b"x"] * 12)),
        2: _src(cdn.add("b", [b"fLaC"] + [b"y"] * 12)),
    }
    active, peak = [0], [0]
    lock = threading.Lock()

    def fetch(url, out):
        with lock:
            active[0] += 1
            peak[0] = max(peak[0], active[0])
        time.sleep(0.02)
        out.write(cdn.blobs[url])
        with lock:
            active[0] -= 1

    store = _store(tmp_path, lambda tid: srcs[tid], fetch)
    ts = [threading.Thread(target=store.ensure, args=({"id": i},)) for i in (1, 2)]
    for t in ts:
        t.start()
    for t in ts:
        t.join(10)
    assert store.ids() == {1, 2}
    assert 1 <= peak[0] <= 4


def test_waiter_queued_before_clear_does_not_rebuild(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("w", [b"fLaC", b"zz"])
    resolver = FakeResolver([_src(urls)])
    store = _store(tmp_path, resolver, cdn)
    cdn.gate = threading.Event()
    errs = []

    def run():
        try:
            store.ensure({"id": 601})
        except Exception as e:
            errs.append(e)

    first = threading.Thread(target=run)
    first.start()
    deadline = time.monotonic() + 5
    while not cdn.calls and time.monotonic() < deadline:
        time.sleep(0.01)
    assert cdn.calls  # first build is under way
    second = threading.Thread(target=run)
    second.start()  # waits on the track lock
    time.sleep(0.1)
    store.clear()
    cdn.gate.set()
    first.join(5)
    second.join(5)

    assert len(errs) == 2
    assert all("cleared" in str(e) for e in errs)
    assert resolver.calls == [601]  # no resolve after the clear
    assert not store.has(601)
    assert os.listdir(store.cache_dir) == []


# ---- the cached file's format (the now-playing badge's source) -----------------


def _streaminfo_flac(rate, bps, channels=2):
    """A FLAC head with a STREAMINFO of the given format (no audio frames)."""
    packed = (rate << 44) | ((channels - 1) << 41) | ((bps - 1) << 36) | 1000
    block = b"\x10\x00\x10\x00" + b"\x00" * 6 + packed.to_bytes(8, "big") + b"\x00" * 16
    return b"fLaC" + b"\x80\x00\x00\x22" + block


def test_read_streaminfo_reads_rate_and_depth(tmp_path):
    p = tmp_path / "a.flac"
    p.write_bytes(_streaminfo_flac(96000, 24) + b"frames")
    info = streamstore.read_streaminfo(str(p))
    assert info is not None
    assert (info["sample_rate"], info["bit_depth"], info["channels"]) == (96000, 24, 2)
    p.write_bytes(_streaminfo_flac(44100, 16))
    info = streamstore.read_streaminfo(str(p))
    assert info is not None
    assert (info["sample_rate"], info["bit_depth"]) == (44100, 16)


@pytest.mark.parametrize(
    "payload",
    [
        b"",
        b"fLaC",
        _streaminfo_flac(96000, 24)[:41],  # one byte short
        b"ID3\x04" + _streaminfo_flac(96000, 24)[4:],  # not FLAC
        b"fLaC\x84\x00\x00\x22" + _streaminfo_flac(96000, 24)[8:],  # first block is not STREAMINFO
        b"fLaC\x80\x00\x00\x10" + _streaminfo_flac(96000, 24)[8:],  # wrong STREAMINFO length
        _streaminfo_flac(0, 24),  # rate 0: unknown
    ],
)
def test_read_streaminfo_unknown_is_none(tmp_path, payload):
    p = tmp_path / "a.flac"
    p.write_bytes(payload)
    assert streamstore.read_streaminfo(str(p)) is None


def test_read_streaminfo_missing_file_is_none(tmp_path):
    assert streamstore.read_streaminfo(str(tmp_path / "gone.flac")) is None


def test_stream_format_of_a_cached_flac_and_when_it_goes_away(tmp_path):
    cdn = FakeCDN()
    urls = cdn.add("bts", [_streaminfo_flac(96000, 24), b"\x01" * 50])
    store = _store(tmp_path, FakeResolver([_src(urls, kind="bts")]), cdn)
    assert store.stream_format(9) is None  # not cached yet
    store.ensure({"id": 9})
    assert store.stream_format(9) == {"sample_rate": 96000, "bit_depth": 24, "lossy": False}
    store.evict(9)
    assert store.stream_format(9) is None  # unlinked at any moment: unknown, never a raise
    assert store.stream_format("not an id") is None
    assert store.stream_format(True) is None


def test_stream_format_follows_a_rebuild_with_another_format(tmp_path):
    """A suspect rebuild (or an eviction and refetch) at another quality: the file read
    on every call, never a memo by id."""
    cdn = FakeCDN()
    hi = cdn.add("hi", [_streaminfo_flac(96000, 24)])
    cd = cdn.add("cd", [_streaminfo_flac(44100, 16)])
    store = _store(tmp_path, FakeResolver([_src(hi, kind="bts"), _src(cd, kind="bts")]), cdn)
    store.ensure({"id": 5})
    assert store.stream_format(5) == {"sample_rate": 96000, "bit_depth": 24, "lossy": False}
    store.ensure({"id": 5}, stale=lambda: True)
    assert store.stream_format(5) == {"sample_rate": 44100, "bit_depth": 16, "lossy": False}


def test_unavailable_store_has_no_format():
    assert streamstore.UnavailableStore("x").stream_format(1) is None


@needs_ffmpeg
def test_aac_fallback_is_noted_lossy_although_the_flac_says_24_bit(tmp_path):
    m4a = _tone(tmp_path, "aac.mp4", ["-c:a", "aac", "-f", "mp4"])
    cdn = FakeCDN()
    urls = cdn.add("aac", [_read(m4a)])
    store = _store(tmp_path, FakeResolver([_src(urls, codec="mp4a.40.2", kind="bts")]), cdn)
    store.ensure({"id": 303})
    fmt = store.stream_format(303)
    assert fmt is not None
    assert fmt["lossy"] is True
    assert fmt["sample_rate"] == 44100
    assert fmt["bit_depth"] == 24  # ffmpeg's: the reason the note exists


@needs_ffmpeg
def test_dash_flac_remux_is_not_lossy(tmp_path):
    mp4 = _tone(
        tmp_path,
        "dash.mp4",
        [
            *["-c:a", "flac", "-strict", "-2", "-sample_fmt", "s16", "-f", "mp4"],
            *["-movflags", "frag_keyframe+empty_moov+default_base_moof"],
        ],
    )
    cdn = FakeCDN()
    urls = cdn.add("dash", _split(_read(mp4), 3))
    store = _store(tmp_path, FakeResolver([_src(urls)]), cdn)
    store.ensure({"id": 304})
    assert store.stream_format(304) == {"sample_rate": 44100, "bit_depth": 16, "lossy": False}


def test_the_lossy_note_follows_the_published_file(tmp_path, monkeypatch):
    """A track first served lossy and rebuilt as FLAC (another quality) is not lossy."""
    cdn = FakeCDN()
    aac = cdn.add("aac", [b"not flac"])
    flac = cdn.add("flac", [_streaminfo_flac(44100, 16)])
    store = _store(
        tmp_path,
        FakeResolver([_src(aac, codec="mp4a.40.2", kind="bts"), _src(flac, kind="bts")]),
        cdn,
    )
    monkeypatch.setattr(
        store,
        "_ffmpeg_to_flac",
        lambda src, dst, copy: open(dst, "wb").write(_streaminfo_flac(44100, 24)),
    )
    store.ensure({"id": 6})
    fmt = store.stream_format(6)
    assert fmt is not None
    assert fmt["lossy"] is True
    store.ensure({"id": 6}, stale=lambda: True)
    assert store.stream_format(6) == {"sample_rate": 44100, "bit_depth": 16, "lossy": False}


def _local_store(tmp_path, music, rel, payload):
    with open(os.path.join(music, rel), "wb") as f:
        f.write(payload)
    return _store(tmp_path, _no_resolve, FakeCDN())


def test_local_flac_copy_is_not_lossy(tmp_path, music):
    rel = "Artist/Album/01 Song.flac"
    store = _local_store(tmp_path, music, rel, _streaminfo_flac(192000, 24) + b"\x00" * 10)
    store.ensure({"id": 81, "source": "local", "file_path": rel})
    assert store.stream_format(81) == {"sample_rate": 192000, "bit_depth": 24, "lossy": False}


@needs_ffmpeg
def test_local_mp3_is_lossy_and_local_wav_is_not(tmp_path, music):
    mp3 = _tone(tmp_path, "tone.mp3", ["-c:a", "libmp3lame"])
    wav = _tone(tmp_path, "tone.wav", ["-c:a", "pcm_s16le"])
    shutil.copy(mp3, os.path.join(music, "Artist", "Album", "02.mp3"))
    shutil.copy(wav, os.path.join(music, "Artist", "Album", "03.wav"))
    store = _store(tmp_path, _no_resolve, FakeCDN())
    store.ensure({"id": 82, "source": "local", "file_path": "Artist/Album/02.mp3"})
    store.ensure({"id": 83, "source": "local", "file_path": "Artist/Album/03.wav"})
    mp3_fmt, wav_fmt = store.stream_format(82), store.stream_format(83)
    assert mp3_fmt is not None
    assert mp3_fmt["lossy"] is True
    assert wav_fmt == {"sample_rate": 44100, "bit_depth": 16, "lossy": False}


def test_stream_format_reads_header_and_note_under_the_publish_lock(tmp_path, monkeypatch):
    """A build publishes (note + rename) under the publish lock: reading both under it
    means they describe the same file, never an old header with a new note."""
    cdn = FakeCDN()
    urls = cdn.add("bts", [_streaminfo_flac(44100, 16)])
    store = _store(tmp_path, FakeResolver([_src(urls, kind="bts")]), cdn)
    store.ensure({"id": 12})
    real = streamstore.read_streaminfo
    held = []

    def spy(path):
        held.append(store._publish_lock.locked())
        return real(path)

    monkeypatch.setattr(streamstore, "read_streaminfo", spy)
    assert store.stream_format(12) is not None
    assert held == [True]


@needs_ffmpeg
def test_an_mp3_named_flac_is_noted_lossy(tmp_path, music):
    mp3 = _tone(tmp_path, "tone.mp3", ["-c:a", "libmp3lame"])
    shutil.copy(mp3, os.path.join(music, "Artist", "Album", "04 Liar.flac"))
    store = _store(tmp_path, _no_resolve, FakeCDN())
    store.ensure({"id": 84, "source": "local", "file_path": "Artist/Album/04 Liar.flac"})
    fmt = store.stream_format(84)
    assert fmt is not None
    assert fmt["lossy"] is True  # the real codec is unknown: no depth is claimed
