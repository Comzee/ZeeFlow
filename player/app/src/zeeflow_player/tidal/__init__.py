# SPDX-License-Identifier: MIT
"""Everything that talks to TIDAL, in dependency order:

    errors.py       the kinds of failure, which app.py turns into HTTP answers
    gateway.py      the ONLY doorway to TIDAL: at most three calls at once, waiting on 429,
                    refreshing the login on 401, the address of a track's audio
    serializers.py  one normalizer per entity; accepts tidalapi objects OR raw API answers and
                    emits the same field set either way
    models.py       the response models, mirroring the serializers
    service.py      the functions the routes want (search, favorites, playlists, ...)

Route modules import `service` (and `models` for response_model); nothing outside this package
touches tidalapi's calls or state.tidal_session. The library is tidalapi, LGPL-3.0-or-later,
https://github.com/EbbLabs/python-tidal; it is not made by TIDAL.
"""
