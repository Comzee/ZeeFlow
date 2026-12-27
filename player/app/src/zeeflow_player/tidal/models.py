# SPDX-License-Identifier: MIT
"""Typed response models, mirroring tidal/serializers.py field-for-field.

Used as `response_model` on the entity endpoints so /docs shows real response
shapes and serializer drift fails loudly (validation error) instead of
silently dropping fields — the mechanism that would have caught the
ReplayGain divergence. Endpoints with heterogeneous payloads (browse home,
genre content) stay unmodeled on purpose.

NOTE: FastAPI drops response keys that aren't declared on the model. Adding a
field to a serializer therefore REQUIRES adding it here too, or the frontend
never sees it.
"""

from pydantic import BaseModel


class TrackOut(BaseModel):
    id: int
    name: str
    version: str | None = None  # TIDAL's own: "Four Tet Remix", "Live", "Remastered 2011"
    artist: str
    artist_id: int | None = None
    album: str
    album_id: int | None = None
    duration: int
    album_art: str
    album_art_hires: str
    bpm: int | None = None
    key: str | None = None
    replay_gain: float | None = None
    peak: float | None = None
    explicit: bool = False
    is_hi_res_lossless: bool | None = None
    media_metadata_tags: list[str] | None = None
    unavailable: bool = False


class AlbumOut(BaseModel):
    id: int | None
    name: str
    version: str | None = None
    artist: str
    artist_id: int | None = None
    album_art: str
    year: int | None = None
    num_tracks: int | None = None
    explicit: bool = False
    media_metadata_tags: list[str] | None = None


class ArtistOut(BaseModel):
    id: int
    name: str
    image: str


class ArtistDetailOut(ArtistOut):
    bio: str | None = None


class PlaylistOut(BaseModel):
    id: str
    name: str
    description: str
    image: str
    num_tracks: int
    creator: str
    type: str = "playlist"


class SaveToPlaylistOut(BaseModel):
    """POST /api/queue/save-to-playlist: the playlist after the adds, whether it was created,
    how many tracks Tidal added, how many local entries were skipped and how many Tidal ids it
    did not add (already in the playlist, or gone from Tidal)."""

    playlist: PlaylistOut
    created: bool
    added: int
    skipped_local: int
    not_added: int


class MixOut(BaseModel):
    id: str
    title: str
    sub_title: str
    image: str


# --- Endpoint envelopes ---


class SearchOut(BaseModel):
    tracks: list[TrackOut]
    albums: list[AlbumOut]
    artists: list[ArtistOut]
    playlists: list[PlaylistOut]


class TracksPageOut(BaseModel):
    tracks: list[TrackOut]
    offset: int
    limit: int


class AlbumsPageOut(BaseModel):
    albums: list[AlbumOut]
    offset: int
    limit: int


class ArtistsPageOut(BaseModel):
    artists: list[ArtistOut]
    offset: int
    limit: int


class FavoritesAllOut(BaseModel):
    tracks: list[TrackOut]
    count: int


class FavoriteIdsOut(BaseModel):
    ids: list[int]


class AlbumTracksOut(BaseModel):
    album: AlbumOut
    tracks: list[TrackOut]


class AlbumsOut(BaseModel):
    albums: list[AlbumOut]


class ArtistsOut(BaseModel):
    artists: list[ArtistOut]


class PlaylistsOut(BaseModel):
    playlists: list[PlaylistOut]


class PlaylistTracksOut(BaseModel):
    name: str
    description: str
    image: str
    tracks: list[TrackOut]


class MixesOut(BaseModel):
    mixes: list[MixOut]


class MixTracksOut(BaseModel):
    title: str
    sub_title: str
    tracks: list[TrackOut]
