# SPDX-License-Identifier: MIT
"""The blind listening test for the page. The host makes the versions, holds the hidden order and
counts (../control-api.md, "Listening test"); here every test is written down, so that several
are not told as one.

What a listener presses goes in the body, never in an address: the log of requests has addresses in
it."""

import logging
import threading
from datetime import UTC, datetime
from typing import Any

from zeeflow_player import db, listening, player, state, web
from zeeflow_player.host import HostError, HostRefused

router = web.router()
log = logging.getLogger(__name__)
_writing = threading.Lock()
SETTING = "listening_tests"


def _with_log(test: dict[str, Any]) -> dict[str, Any]:
    now = datetime.now(UTC)
    with _writing:
        try:
            tests = listening.load(db.get_setting(SETTING))
        except db.StoreError as e:
            log.warning("The list of listening tests cannot be read: %s", e)
            return {**test, "together": None, "log": []}
        track = (player.ui_state or {}).get("current_track") or {}
        name = " - ".join(x for x in (track.get("artist"), track.get("title")) if x) or None
        session = test.get("session")
        new = session and not listening.knows(tests, session["seal"])
        if listening.note(tests, test, name, now, _present(test) if new else None):
            db.set_setting(SETTING, listening.dump(tests))
    seal = (test.get("session") or {}).get("seal")
    # the test that is on is no news before it is over
    shown = [e for e in tests if e["seal"] != seal or test.get("result")]
    return {**test, "together": listening.together(tests, seal, now), "log": shown[-20:]}


def _present(test: dict[str, Any]) -> dict[str, str] | None:
    """What A is: the output that plays and the settings A was made with, in the host's own words.
    What is chosen by now may be something else."""
    try:
        return {"output": player.core.snapshot["active_output"], **test["report"]["a"]}
    except (KeyError, TypeError):
        return None


@router.get("/api/host/listening-test")
def get_test():
    try:
        return _with_log(state.host.listening())
    except HostRefused as e:
        raise player.PlayerError(e.status if e.status == 404 else 502, str(e), e.code) from e
    except HostError as e:
        raise player.PlayerError(503, str(e), e.code) from e


@router.put("/api/host/listening-test")
def prepare_test(req: state.ListeningRequest):
    return _with_log(
        player.run(player.Listening(body=req.model_dump(exclude_none=True), prepare=True))
    )


@router.post("/api/host/listening-test")
def act_in_test(req: state.ListeningAct):
    return _with_log(
        player.run(player.Listening(body=req.model_dump(exclude_none=True), prepare=False))
    )
