# SPDX-License-Identifier: MIT
"""Search and album/track endpoints — thin translations to tidal.service.
Upstream failures (404/429/not logged in) surface via the TidalError handler in
app.py; no per-route try/except needed."""

from fastapi import HTTPException, Query

from zeeflow_player import player, web
from zeeflow_player.tidal import models, service

router = web.router()


@router.get("/api/search", response_model=models.SearchOut)
def search(q: str = Query(..., min_length=1)):
    return service.search(q)


@router.get("/api/album/{album_id}/tracks", response_model=models.AlbumTracksOut)
def album_tracks(album_id: int):
    return service.album_detail(album_id)


@router.get("/api/album/{album_id}/similar", response_model=models.AlbumsOut)
def album_similar(album_id: int):
    return {"albums": service.album_similar(album_id)}


@router.get("/api/album/{album_id}/review")
def album_review(album_id: int):
    return {"review": service.album_review(album_id)}


@router.get("/api/track/{track_id}/lyrics")
def track_lyrics(track_id: int):
    return {"lyrics": service.track_lyrics(track_id)}


@router.post("/api/track/{track_id}/radio")
def track_radio(track_id: int):
    """Get similar tracks, replace the queue, start playing."""
    serialized = service.track_radio(track_id)
    if not serialized:
        return {"ok": False, "error": "No similar tracks found"}
    try:
        player.run(player.QueueAddBulk(tracks=serialized, play=True))
    except player.PlayerError as e:
        raise HTTPException(e.status, e.detail) from e
    return {"ok": True, "tracks": len(serialized)}
