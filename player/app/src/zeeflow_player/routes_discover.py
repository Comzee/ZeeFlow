# SPDX-License-Identifier: MIT
"""Discovery endpoints (mixes, browse, genres) — thin translations to
tidal.service. Browse/genre payloads are heterogeneous (mixed entity types
per category), so they deliberately carry no response_model."""

from zeeflow_player import web
from zeeflow_player.tidal import models, service

router = web.router()


@router.get("/api/mixes", response_model=models.MixesOut)
def get_mixes():
    return service.mixes()


@router.get("/api/mixes/{mix_id}/tracks", response_model=models.MixTracksOut)
def get_mix_tracks(mix_id: str):
    return service.mix_tracks(mix_id)


@router.get("/api/browse/home")
def browse_home():
    """Curated content from the Tidal home page, organized by category."""
    return service.browse_home()


@router.get("/api/playlists/{playlist_id}/tracks", response_model=models.PlaylistTracksOut)
def get_playlist_tracks(playlist_id: str):
    return service.playlist_tracks(playlist_id)


@router.get("/api/genres")
def get_genres():
    return service.genres()


@router.get("/api/genres/{genre_path:path}")
def get_genre_content(genre_path: str):
    return service.genre_content(genre_path)
