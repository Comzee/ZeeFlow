# SPDX-License-Identifier: MIT
"""The kinds of failure at TIDAL. app.py has one exception handler that maps `.status` to the
HTTP answer, so routes need no try/except of their own."""


class TidalError(Exception):
    """Base for all gateway failures. `.status` is the HTTP status routes
    should surface."""

    status = 502


class AuthRequired(TidalError):
    """No usable login, or a failed token refresh."""

    status = 503


class NotLoggedIn(AuthRequired):
    """There is no login, or it is not ready yet after a start: nothing was asked of TIDAL."""


class NotFound(TidalError):
    """404 from Tidal — includes delisted/geo-blocked content:
    there is no availability flag on fetch, dead tracks just 404."""

    status = 404


class Forbidden(TidalError):
    """A write to something the user does not own (someone else's playlist)."""

    status = 403


class RateLimited(TidalError):
    """429 that survived the gateway's retries. Callers must treat this as
    "unknown", never as "unavailable"."""

    status = 503

    def __init__(self, message: str = "Tidal rate limit", retry_after: float = 0.0):
        super().__init__(message)
        self.retry_after = retry_after


class Upstream(TidalError):
    """Any other non-200 from Tidal (bad manifest, 5xx, gate-header 400...)."""

    status = 502
