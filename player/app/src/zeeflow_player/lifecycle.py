# SPDX-License-Identifier: MIT
"""The stop flag: set on SIGTERM and Ctrl+C so that long answers end on their own.

The server waits for every open connection before it stops, and a page's live status stream
(`/api/player/events`) never closes by itself: each stream looks at `draining` on every tick and
returns, so a stop takes well under a second.
"""

from __future__ import annotations

import signal
import threading
from collections.abc import Callable
from types import FrameType
from typing import Any

draining = threading.Event()


def watch_signals() -> None:
    """Chain onto the server's own handlers (call it while the app starts, in the main thread)."""
    if threading.current_thread() is not threading.main_thread():
        return
    # SIGBREAK: Ctrl+Break, what a Windows service wrapper may send
    for name in ("SIGTERM", "SIGINT", "SIGBREAK"):
        sig = getattr(signal, name, None)
        previous = signal.getsignal(sig) if sig is not None else None
        if sig is None or not callable(previous):
            continue

        def handler(
            signum: int,
            frame: FrameType | None,
            _previous: Callable[[int, FrameType | None], Any] = previous,
        ) -> None:
            draining.set()
            _previous(signum, frame)

        signal.signal(sig, handler)
