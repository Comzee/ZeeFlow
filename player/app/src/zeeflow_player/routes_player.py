# SPDX-License-Identifier: MIT
"""Player control, seek, volume, status, queue, quality, play-album endpoints.

Handlers are thin: Tidal fetches/serialization happen here on the request
thread, every playback-state mutation is a command submitted to the player
core (player.py). No locks in this file — reads come from core snapshots."""

import asyncio
import json
import logging
import time
from typing import Annotated

from fastapi import Body, HTTPException
from fastapi.responses import StreamingResponse

from zeeflow_player import db, lifecycle, player, state, web
from zeeflow_player.host import HostError, HostRefused
from zeeflow_player.tidal import gateway, models, service

router = web.router()
log = logging.getLogger(__name__)


_run = player.run  # a PlayerError becomes the HTTP answer in app.py


# --- Component status ---


@router.get("/api/status")
def component_status():
    """What works and what does not, for the page's banners.
    stream: the file listener, the cache folder, ffmpeg.
    tidal: search and TIDAL tracks work. tidal_login: somebody has logged in once; without a
    login a missing TIDAL is no fault, local files play all the same.
    host: the host answers and takes our commands (host_fault says what is wrong)."""
    tidal_up = state.tidal_session is not None
    stream = player.stream_health()
    snap = player.core.snapshot
    fault = snap.get("host_fault")
    host_up = state.host.connected and not fault
    return {
        "ok": (tidal_up or not state.tidal_login) and stream["ok"] and host_up,
        "tidal": tidal_up,
        "tidal_login": state.tidal_login,
        "stream": stream,
        "host": host_up,
        "host_fault": fault["reason"] if fault else None,
        "active_output": snap["active_output"],
    }


# --- Host ---


@router.get("/api/host")
def get_host():
    info = state.host.info or {}
    return {
        "configured": state.host.configured,
        "connected": state.host.connected,
        "name": info.get("name"),
        "api_version": info.get("api_version"),
        "features": info.get("features") or [],
    }


@router.post("/api/host/session")
def take_host_session(req: state.HostSessionRequest):
    """Take control from another player. The page asks the user before it calls this."""
    return _run(player.TakeControl())


@router.get("/api/host/dsp")
def get_host_dsp(output: str):
    """What the host can compute with for `output`, as the host lists it (../control-api.md)."""
    try:
        return state.host.dsp(output)
    except HostRefused as e:
        raise player.PlayerError(e.status if e.status == 404 else 502, str(e), e.code) from e
    except HostError as e:
        raise player.PlayerError(503, str(e), e.code) from e


@router.post("/api/host/dsp")
def set_host_dsp(req: state.DspRequest):
    return _run(player.SetDsp(output=req.output, choose=req.choose, when=req.when))


# --- Quality ---


@router.get("/api/quality")
def get_quality():
    return {"quality": state.QUALITY_NAMES.get(gateway.session().audio_quality, "hi_res")}


@router.post("/api/quality")
def set_quality(req: state.QualityRequest):
    q = state.QUALITY_MAP.get(req.quality)
    if not q:
        raise HTTPException(400, f"Invalid quality: {req.quality}. Use 'lossless' or 'hi_res'")
    # The session is the only quality authority: every fetch resolves
    # its manifest at this setting.
    gateway.session().audio_quality = q
    name = state.QUALITY_NAMES[q]
    db.set_setting("quality", name)
    log.info("Quality set to: %s", name)
    return {"quality": name}


# --- Player control ---


@router.post("/api/player/play")
def player_play(req: state.PlayRequest | None = None):
    if req and req.track_id:
        return _run(player.PlayNew(meta=service.track_meta(req.track_id)))
    return _run(player.Resume())


@router.post("/api/player/pause")
def player_pause():
    return _run(player.Pause())


@router.post("/api/player/stop")
def player_stop(req: state.StopRequest | None = None):
    return _run(player.Stop(expect_output=req.expect_output if req else None))


@router.post("/api/player/next")
def player_next():
    return _run(player.Next())


@router.post("/api/player/prev")
def player_prev():
    return _run(player.Prev())


@router.post("/api/player/seek")
def player_seek(req: state.SeekRequest):
    log.info("Seek position=%.1f", req.position)
    return _run(player.Seek(position=req.position))


@router.post("/api/player/volume")
def player_volume(req: state.VolumeRequest):
    return _run(
        player.SetVolume(
            value=req.value,
            expect_output=req.expect_output,
            from_value=req.from_value,
            allow_large_step=req.allow_large_step,
        )
    )


# --- ReplayGain volume matching ---


@router.get("/api/player/volume-match")
def get_volume_match():
    snap = player.core.snapshot
    return {"enabled": snap["volume_match"], "baseline": snap["volume_match_baseline"]}


@router.post("/api/player/volume-match")
def set_volume_match(req: state.VolumeMatchRequest):
    return _run(player.SetVolumeMatch(enabled=req.enabled, baseline=req.baseline))


@router.get("/api/player/status")
def player_status():
    """Slim status: fast-changing state only. The queue rides a separate
    fetch, signaled by queue_version."""
    return _status_payload()


def _status_payload() -> dict:
    """The slim status."""
    return player.build_status(player.ui_state, player.core.snapshot)


# --- Server-Sent Events: push channel replacing client polling ---

SSE_POLL_SECONDS = 0.2  # server-side change-detection cadence
SSE_KEEPALIVE_SECONDS = 15.0


@router.get("/api/player/events")
async def player_events():
    """SSE stream of slim status payloads. Emits only when something actually
    changed (plus a keepalive resend), so an idle player is near-silent while
    a playing one ticks ~1 Hz with position updates. Clients watch
    queue_version and refetch /api/queue when it moves.

    Deliberately async — exempt from the rule that handlers are sync because it does
    no blocking I/O at all: it reads in-process snapshot dicts and sleeps on
    the event loop. A sync generator would pin a threadpool thread per client
    for the lifetime of the connection."""

    async def gen():
        last_payload = None
        last_sent = 0.0
        # Ends on SIGTERM (lifecycle.draining), so the drain never waits on an open stream.
        while not lifecycle.draining.is_set():
            payload = json.dumps(_status_payload(), default=str)
            now = time.monotonic()
            if payload != last_payload or now - last_sent >= SSE_KEEPALIVE_SECONDS:
                yield f"data: {payload}\n\n"
                last_payload, last_sent = payload, now
            await asyncio.sleep(SSE_POLL_SECONDS)

    return StreamingResponse(
        gen(),
        media_type="text/event-stream",
        headers={"Cache-Control": "no-cache", "X-Accel-Buffering": "no"},
    )


# --- Queue ---


@router.get("/api/queue")
def get_queue():
    """Full queue + the version it corresponds to. Entries carry a
    stable entry_id — the address for remove/play-at."""
    snap = player.core.snapshot
    return {"tracks": snap["queue"], "queue_version": snap["queue_version"]}


@router.post("/api/queue/add")
def queue_add(req: state.PlayRequest):
    if not req or not req.track_id:
        raise HTTPException(400, "track_id required")
    return _run(player.QueueAdd(meta=service.track_meta(req.track_id)))


@router.post("/api/queue/add-bulk")
def queue_add_bulk(req: state.BulkAddRequest):
    """Add multiple tracks with metadata. Frontend sends pre-fetched data — no Tidal API calls."""
    if not req.tracks:
        raise HTTPException(400, "tracks required")
    metas = [t.model_dump() for t in req.tracks]  # extras (source, file_path) pass through
    return _run(player.QueueAddBulk(tracks=metas, play=req.play, continues=req.continues))


@router.post("/api/queue/play")
def queue_play_all(req: state.QueuePlayRequest | None = None):
    """Play queue: specific entry (by stable entry_id), or resume from
    the active index, or start from track 1."""
    return _run(
        player.QueuePlay(entry_id=req.entry_id if req else None, index=req.index if req else None)
    )


@router.post("/api/queue/clear")
def queue_clear():
    return _run(player.QueueClear())


@router.post("/api/queue/undo-clear")
def queue_undo_clear():
    """One-shot undo of the last clear (the shells' 'Queue cleared — Undo'
    toast). 404s once the snapshot is gone: already undone, never cleared,
    or the queue changed since the clear."""
    return _run(player.QueueUndoClear())


def queue_save_order(snap: dict) -> tuple[list[str], int]:
    """The queue's Tidal track ids in the order a playlist keeps, and how many local entries
    were left out. Shuffled: the order Shuffle OFF restores (by rank, entries without a valid
    rank last, as the core sorts); else the queue as shown. Reads the published snapshot only
    (a sorted copy; no entry dict or list of it is touched)."""
    queue = snap.get("queue") or []
    if snap.get("shuffle_enabled"):
        queue = sorted(
            queue,
            key=lambda t: (
                t[player.RANK_KEY] if player._is_rank(t.get(player.RANK_KEY)) else float("inf")
            ),
        )
    ids = [str(t["id"]) for t in queue if t.get("source") != "local"]
    return ids, len(queue) - len(ids)


@router.post("/api/queue/save-to-playlist", response_model=models.SaveToPlaylistOut)
def queue_save_to_playlist(req: state.SaveToPlaylistRequest):
    """Save the queue's Tidal tracks as a new playlist (`name`) or add them to one of the user's
    own (`playlist_id`, tracks it already holds skipped). Local entries are skipped and counted;
    a queue with no Tidal track is a 400 and creates nothing."""
    ids, skipped_local = queue_save_order(player.core.snapshot)
    if not ids:
        raise HTTPException(400, "The queue has no Tidal tracks to save")
    res = service.save_to_playlist(
        ids,
        name=req.name,
        playlist_id=str(req.playlist_id) if req.playlist_id is not None else None,
    )
    return {**res, "skipped_local": skipped_local}


@router.post("/api/queue/remove")
def queue_remove(req: state.QueueRemoveRequest):
    """Remove by stable entry_id: an index would remove the wrong track
    whenever the queue shifted between render and click."""
    return _run(player.QueueRemove(entry_id=req.entry_id))


# --- Play album ---


@router.post("/api/play/album/{album_id}")
def play_album(album_id: int):
    metas = service.album_detail(album_id)["tracks"]
    res = _run(player.QueueAddBulk(tracks=metas, play=True)) or {}
    return {"ok": True, "tracks": res["queue_length"]}


# --- Repeat / Shuffle ---


@router.get("/api/player/repeat")
def get_repeat():
    return {"mode": player.core.snapshot["repeat_mode"]}


@router.post("/api/player/repeat")
def set_repeat(req: state.RepeatRequest):
    if req.mode not in ("off", "all", "one"):
        raise HTTPException(400, "Invalid mode. Use 'off', 'all', or 'one'")
    return _run(player.SetRepeat(mode=req.mode))


@router.get("/api/player/shuffle")
def get_shuffle():
    return {"enabled": player.core.snapshot["shuffle_enabled"]}


@router.post("/api/player/shuffle")
def set_shuffle(req: state.ShuffleRequest):
    """ON reorders the queue (the active entry first, the rest random), OFF restores the order
    before; playback is not interrupted. Answers the state after: `enabled` is false when ON was
    asked on an empty queue."""
    return _run(player.SetShuffle(enabled=req.enabled))


# --- Output ---


@router.get("/api/output")
def get_output():
    """The outputs the host has (none before it was seen), with the limits it holds."""
    outputs = (state.host.info or {}).get("outputs") or []
    return {
        "active": player.core.snapshot["active_output"],
        "outputs": [
            {
                "name": o["output_id"],
                "label": o.get("name") or o["output_id"],
                "min_db": o.get("min_db"),
                "max_db": o.get("max_db"),
                "max_step_up_db": o.get("max_step_up_db"),
                # plays from the target's memory: no pause, volume or stop reaches it meanwhile
                "preload": bool(o.get("preload")),
            }
            for o in outputs
        ],
    }


@router.post("/api/output")
def set_output(req: state.OutputRequest):
    return _run(player.SwitchOutput(name=req.output))


# --- UI State persistence ---


@router.get("/api/ui-state")
def get_ui_state():
    raw = db.get_setting("ui_state")
    if raw:
        return json.loads(raw)
    return {}


@router.post("/api/ui-state")
def set_ui_state(body: Annotated[dict, Body()]):
    if not db.set_setting("ui_state", json.dumps(body)):
        # No in-memory copy: a success answer would tell the desktop it kept state that was dropped.
        raise HTTPException(
            status_code=503, detail="UI state could not be saved: database unavailable"
        )
    return {"ok": True}
