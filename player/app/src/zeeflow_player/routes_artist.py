# SPDX-License-Identifier: MIT
"""Artist detail endpoints — thin translations to tidal.service.
Unknown/delisted artist ids raise tidal.errors.NotFound in the gateway,
which app.py's handler turns into a 404."""

from fastapi import Query

from zeeflow_player import web
from zeeflow_player.tidal import models, service

router = web.router()


@router.get("/api/artist/{artist_id}", response_model=models.ArtistDetailOut)
def get_artist(artist_id: int):
    return service.artist_detail(artist_id)


@router.get("/api/artist/{artist_id}/top-tracks", response_model=models.TracksPageOut)
def artist_top_tracks(
    artist_id: int,
    limit: int = Query(20, ge=1, le=100),
    offset: int = Query(0, ge=0),
):
    return service.artist_top_tracks(artist_id, limit, offset)


@router.get("/api/artist/{artist_id}/albums", response_model=models.AlbumsPageOut)
def artist_albums(
    artist_id: int,
    limit: int = Query(50, ge=1, le=200),
    offset: int = Query(0, ge=0),
):
    return service.artist_albums(artist_id, limit, offset)


@router.get("/api/artist/{artist_id}/singles", response_model=models.AlbumsPageOut)
def artist_singles(
    artist_id: int,
    limit: int = Query(50, ge=1, le=200),
    offset: int = Query(0, ge=0),
):
    return service.artist_singles(artist_id, limit, offset)


@router.get("/api/artist/{artist_id}/similar", response_model=models.ArtistsOut)
def artist_similar(artist_id: int):
    return {"artists": service.artist_similar(artist_id)}
