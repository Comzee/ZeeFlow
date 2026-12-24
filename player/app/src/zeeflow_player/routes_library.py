# SPDX-License-Identifier: MIT
"""Favorites/library endpoints — thin translations to tidal.service."""

from fastapi import Query

from zeeflow_player import web
from zeeflow_player.tidal import models, service

router = web.router()


@router.get("/api/favorites", response_model=models.TracksPageOut)
def favorites(limit: int = Query(50, ge=1, le=200), offset: int = Query(0, ge=0)):
    return service.favorites_page(limit, offset)


@router.get("/api/favorites/all", response_model=models.FavoritesAllOut)
def favorites_all():
    """ALL favorite tracks with full metadata, newest first (cached 5 min).
    Used by Play All / Add All so the user doesn't need to paginate first."""
    return service.favorites_all()


@router.get("/api/favorites/track-ids", response_model=models.FavoriteIdsOut)
def favorite_track_ids():
    """All favorite track IDs for client-side heart state (cached 2 min)."""
    return service.favorite_track_ids()


@router.post("/api/favorites/track/{track_id}")
def add_favorite_track(track_id: int):
    service.add_favorite_track(track_id)
    return {"ok": True}


@router.delete("/api/favorites/track/{track_id}")
def remove_favorite_track(track_id: int):
    service.remove_favorite_track(track_id)
    return {"ok": True}


@router.get("/api/favorites/albums", response_model=models.AlbumsPageOut)
def favorite_albums(
    limit: int = Query(50, ge=1, le=200),
    offset: int = Query(0, ge=0),
    sort: str = Query("date"),
):
    return service.favorite_albums(limit, offset, sort)


@router.get("/api/favorites/album-ids", response_model=models.FavoriteIdsOut)
def favorite_album_ids():
    """All favorite album IDs for client-side heart state (cached 2 min)."""
    return service.favorite_album_ids()


@router.post("/api/favorites/album/{album_id}")
def add_favorite_album(album_id: int):
    service.add_favorite_album(album_id)
    return {"ok": True}


@router.delete("/api/favorites/album/{album_id}")
def remove_favorite_album(album_id: int):
    service.remove_favorite_album(album_id)
    return {"ok": True}


@router.get("/api/favorites/artists", response_model=models.ArtistsPageOut)
def favorite_artists(
    limit: int = Query(50, ge=1, le=200),
    offset: int = Query(0, ge=0),
):
    return service.favorite_artists(limit, offset)


@router.get("/api/playlists", response_model=models.PlaylistsOut)
def user_playlists():
    return service.user_playlists()


@router.get("/api/playlists/followed", response_model=models.PlaylistsOut)
def followed_playlists():
    return service.followed_playlists()
