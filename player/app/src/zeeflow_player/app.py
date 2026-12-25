# SPDX-License-Identifier: MIT
"""The player's web app: `create_app()` builds it, `python -m zeeflow_player` serves it.

- this app on PORT (8877): the web pages (static/) and the API they call.
- the stream store (streamstore.py): fetches a track from TIDAL or reads a local file, and
  keeps it as a plain FLAC file in the cache folder.
- the file listener on STREAM_PORT (8878, streamhttp.py): a second, separate HTTP listener in
  the same process that hands those files to the host, and to nobody else.
- the player core (player.py): owns queue and playback, and tells the host what to play
  (host.py, ../control-api.md).
"""

import contextlib
import importlib.metadata
import inspect
import logging
import re
import threading
import time
from collections.abc import AsyncIterator, Iterable, Iterator
from contextlib import asynccontextmanager
from pathlib import Path

from fastapi import FastAPI, Request, Response
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, RedirectResponse
from fastapi.routing import APIRoute
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel
from starlette.routing import BaseRoute

from zeeflow_player import (
    config,
    db,
    lifecycle,
    login,
    player,
    routes_artist,
    routes_discover,
    routes_library,
    routes_listening,
    routes_local,
    routes_player,
    routes_search,
    routes_youtube,
    state,
    web,
)
from zeeflow_player.auth_tidal import RELOGIN_HINT, load_session, user_name
from zeeflow_player.tidal.errors import TidalError

log = logging.getLogger("zeeflow_player.app")

STATIC = Path(__file__).resolve().parent / "static"
# Route handlers are plain `def`: they all do blocking I/O, and an async one would stall every
# other request. The live status stream is the one exception under /api/: it only reads dicts
# and sleeps on the event loop.
ASYNC_EXEMPT = frozenset({"/api/player/events"})


def version() -> str:
    try:
        return importlib.metadata.version("zeeflow-player")
    except importlib.metadata.PackageNotFoundError:
        return "unknown"


def api_routes(routes: Iterable[BaseRoute], prefix: str = "") -> Iterator[tuple[str, APIRoute]]:
    """("/full/path", route) for every APIRoute, also inside included routers: newer FastAPI
    versions keep an included router as one lazy entry (`original_router`,
    `include_context.prefix`) instead of copying its routes into the app."""
    for route in routes:
        router = getattr(route, "original_router", None)
        context = getattr(route, "include_context", None)
        if router is not None and context is not None:
            yield from api_routes(router.routes, prefix + getattr(context, "prefix", ""))
        elif isinstance(route, APIRoute):
            yield prefix + route.path, route


def async_api_routes(app: FastAPI) -> list[str]:
    """Every async handler under /api/ but the exemptions (must be empty)."""
    return [
        path
        for path, r in api_routes(app.routes)
        if path.startswith("/api/")
        and path not in ASYNC_EXEMPT
        and inspect.iscoroutinefunction(r.endpoint)
    ]


# --- TIDAL at the start: in the background, and optional ---


def _restore_quality():
    """Apply the saved quality to the TIDAL session. The session is the only place that holds
    it: every fetch asks for its address at the current setting."""
    saved_quality = db.get_setting("quality")
    session = state.tidal_session
    if session is not None and saved_quality and saved_quality in state.QUALITY_MAP:
        session.audio_quality = state.QUALITY_MAP[saved_quality]
        log.info("Quality restored: %s", saved_quality)


def _start_tidal_threads():
    """Background threads that need a live TIDAL session (without one,
    validate_queue_availability would mark every queued track unavailable)."""
    from zeeflow_player.tidal.service import preload_discover, preload_library

    threading.Thread(target=player.validate_queue_availability, daemon=True).start()
    threading.Thread(target=preload_library, daemon=True).start()
    threading.Thread(target=preload_discover, daemon=True).start()


TIDAL_RETRY_INITIAL = 30  # seconds; doubles per failed attempt
TIDAL_RETRY_MAX = 600


def _connect_tidal() -> None:
    """Restore the TIDAL session and keep trying. With no login saved the player runs on local
    files alone and looks every TIDAL_RETRY_INITIAL s whether one was made meanwhile (the login
    command writes it to the database). Logging in is a request to TIDAL that can take long or
    fail: it never holds up the start."""
    delay, first = TIDAL_RETRY_INITIAL, True
    while not lifecycle.draining.is_set():
        session = None
        try:
            state.tidal_login = db.load_tidal_session() is not None
            if state.tidal_login:
                session = load_session()
        except Exception as e:
            log.warning("TIDAL session not restored (%s)", type(e).__name__)
        if session is not None:
            state.tidal_session = session
            log.info("TIDAL: logged in as %s", user_name(session))
            _restore_quality()
            _start_tidal_threads()
            return
        if not state.tidal_login:
            if first:
                log.info("No TIDAL login: local files only. To add one: %s", RELOGIN_HINT)
            delay = TIDAL_RETRY_INITIAL
        else:
            log.warning("TIDAL is not available, next try in %d s", delay)
        first = False
        time.sleep(delay)
        if state.tidal_login:
            delay = min(delay * 2, TIDAL_RETRY_MAX)


# --- Start and stop ---


@asynccontextmanager
async def run_app(app: FastAPI) -> AsyncIterator[None]:
    bad = async_api_routes(app)
    assert not bad, f"async handlers stall the event loop: {bad}"

    db.init()  # a database that cannot be opened ends the start: nothing would be remembered
    state.tidal_session = None
    state.host.session_id = db.get_setting("host_session") or None

    saved_repeat = db.get_setting("repeat_mode")
    repeat_mode = saved_repeat if saved_repeat in ("off", "all", "one") else "off"

    volume_match_enabled = db.get_setting("volume_match_enabled") == "true"
    volume_match_baseline = 0
    saved_vbase = db.get_setting("volume_match_baseline")
    if saved_vbase is not None:
        with contextlib.suppress(ValueError):
            volume_match_baseline = max(-60, min(0, int(saved_vbase)))

    saved_queue = db.load_queue()
    # Local entries that were queued before their picture or their audio properties could be
    # read get them here, while the queue is still a plain list and not yet the core's.
    filled = routes_local.backfill_local_art(saved_queue)
    if filled:
        log.info("Local cover art filled in on %d restored queue entries", filled)
    filled = routes_local.backfill_local_audio(saved_queue)
    if filled:
        log.info("Local audio properties filled in on %d restored queue entries", filled)
    active_index = -1
    saved_idx = db.get_setting("active_track_index")
    if saved_queue and saved_idx is not None:
        with contextlib.suppress(ValueError):
            active_index = int(saved_idx)
        if not (0 <= active_index < len(saved_queue)):
            active_index = -1

    # The file listener first: the core may load a track as soon as it starts.
    player.start_stream()
    player.start(
        initial_queue=saved_queue,
        active_index=active_index,
        repeat_mode=repeat_mode,
        volume_match_enabled=volume_match_enabled,
        volume_match_baseline=volume_match_baseline,
    )
    log.info(
        "Player started: host=%s music=%s queue=%d active=%d",
        config.HOST_URL or "not set",
        config.MUSIC_ROOT,
        len(saved_queue),
        active_index,
    )
    threading.Thread(target=_connect_tidal, name="tidal-session", daemon=True).start()

    lifecycle.watch_signals()
    try:
        yield
    finally:
        # The live streams have ended and the server has closed its connections.
        lifecycle.draining.set()
        player.stop_stream()
        db.close()


# Phones get the touch page. ?desktop=1 / ?mobile=1 force either, and the choice is remembered in
# a cookie so that it survives a reload.
_MOBILE_UA = re.compile(r"Mobi|Android|iPhone|iPod|webOS|BlackBerry|IEMobile|Opera Mini", re.I)
_SHELLS = {"desktop": STATIC / "index.html", "mobile": STATIC / "mobile.html"}


class LoginRequest(BaseModel):
    password: str


def _login_secret() -> str:
    """The secret the login cookie is signed with, made at the first use."""
    secret = db.get_setting("login_secret")
    if not secret:
        secret = login.new_secret()
        if not db.set_setting("login_secret", secret):
            raise db.StoreError("the login secret could not be saved")
    return secret


def add_error_handlers(app: FastAPI) -> None:
    """Every refusal the pages act on is {"detail": text, "code": word or null}."""

    @app.exception_handler(player.PlayerError)
    def player_error(request: Request, exc: Exception) -> JSONResponse:
        assert isinstance(exc, player.PlayerError)
        return JSONResponse({"detail": exc.detail, "code": exc.code}, status_code=exc.status)

    @app.exception_handler(TidalError)
    def tidal_error(request: Request, exc: Exception) -> JSONResponse:
        """404 for content TIDAL no longer has, 503 without a login or when asked too often,
        502 for the rest. Route handlers need no try/except for TIDAL."""
        assert isinstance(exc, TidalError)
        return JSONResponse({"detail": str(exc), "code": None}, status_code=exc.status)


def create_app() -> FastAPI:
    web.setup_logging(config.LOG_LEVEL)
    gate = login.Login(config.PLAYER_PASSWORD, _login_secret)
    if not gate.on and config.UI_BIND not in config.LOOPBACK:
        log.warning(
            "No login: everybody who reaches %s:%d controls the player. Set PLAYER_PASSWORD, or "
            "put a reverse proxy with a login in front.",
            config.UI_BIND,
            config.PORT,
        )

    # no /docs: those pages load scripts from a public server
    app = FastAPI(title="ZeeFlow player", lifespan=run_app, docs_url=None, redoc_url=None)
    app.add_middleware(
        web.Gate,
        login=gate,
        public_origin=config.PUBLIC_ORIGIN,
        allowed_hosts=config.ALLOWED_HOSTS,
    )
    app.add_middleware(web.Plumbing)  # added last: the outermost
    add_error_handlers(app)

    for module in (
        routes_search,
        routes_player,
        routes_listening,
        routes_library,
        routes_discover,
        routes_artist,
        routes_local,
        routes_youtube,
    ):
        app.include_router(module.router)

    def cookie_options(request: Request) -> dict:
        # `Secure` only where there is HTTPS: on plain HTTP the browser would drop the cookie
        https = request.url.scheme == "https" or (config.PUBLIC_ORIGIN or "").startswith("https:")
        return {"httponly": True, "secure": https}

    @app.get("/api/health")
    def health() -> JSONResponse:
        """Only the database counts: with the host off or TIDAL down the page still works."""
        try:
            db.database().check()
        except Exception as e:
            log.error("Health: database (%s)", db.describe(e))
            return JSONResponse({"status": "error"}, status_code=503)
        return JSONResponse({"status": "ok"})

    @app.get("/api/version")
    def get_version() -> dict[str, str]:
        return {"version": version()}

    @app.get("/login")
    def login_page() -> Response:
        return HTMLResponse(login.PAGE) if gate.on else RedirectResponse("/", status_code=303)

    @app.post("/login")
    async def do_login(req: LoginRequest, request: Request) -> JSONResponse:
        if not gate.on or not await gate.password_ok(req.password):
            return JSONResponse(
                {"detail": "Wrong password", "code": "wrong_password"}, status_code=401
            )
        answer = JSONResponse({"ok": True})
        answer.set_cookie(
            login.COOKIE,
            gate.new_cookie(),
            max_age=login.VALID_S,
            samesite="lax",
            **cookie_options(request),
        )
        return answer

    @app.post("/api/logout")
    def logout() -> JSONResponse:
        answer = JSONResponse({"ok": True})
        answer.delete_cookie(login.COOKIE)
        return answer

    @app.get("/")
    def root(request: Request) -> FileResponse:
        forced = next((s for s in _SHELLS if s in request.query_params), None)
        shell = forced or request.cookies.get("shell")
        if shell not in _SHELLS:
            ua = request.headers.get("user-agent", "")
            shell = "mobile" if _MOBILE_UA.search(ua) else "desktop"
        resp = FileResponse(_SHELLS[shell])
        if forced:
            resp.set_cookie(
                "shell",
                forced,
                max_age=365 * 24 * 3600,
                samesite="lax",
                **cookie_options(request),
            )
        return resp

    # Last: the files under static/, which are part of the installed package.
    app.mount("/static", StaticFiles(directory=STATIC, check_dir=False), name="static")
    return app
