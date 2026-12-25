# SPDX-License-Identifier: MIT
"""The list of listening tests this player has seen, and what it means that there were several.

Somebody who hears nothing is told "heard" in 5 of 100 tests. Who makes ten tests and tells of the
best one has a 40 % chance of telling of luck. So every test is written down when it begins, with
its seal; one that was given up counts too. How the test works: docs/dsp/listening-test.md in the
repo.

No I/O here: `routes_listening.py` keeps the list in the settings.
"""

from __future__ import annotations

import json
import math
from datetime import UTC, datetime, timedelta
from typing import Any

ALPHA = 0.05
KEPT = 300
COUNTED = timedelta(days=30)  # older tests are listed, not counted
FOUND = ("heard", "prefers_a", "prefers_b")


def load(text: str | None) -> list[dict]:
    """The list as it was saved; an unreadable one is an empty one."""
    try:
        log = json.loads(text or "[]")
    except ValueError:
        return []
    return (
        [e for e in log if isinstance(e, dict) and e.get("seal")] if isinstance(log, list) else []
    )


def dump(log: list[dict]) -> str:
    return json.dumps(log[-KEPT:], ensure_ascii=False)


def note(
    log: list[dict], test: dict[str, Any], track: str | None, now: datetime, a: Any = None
) -> bool:
    """Write down what the host says of the test that is on. `a`: the sound settings of A, so that
    the same two are known again. True when the list has changed."""
    session = test.get("session")
    if not session:
        return False
    entry = next((e for e in log if e["seal"] == session["seal"]), None)
    result = test.get("result")
    if entry is None:
        entry = {
            "seal": session["seal"],
            "at": now.isoformat(timespec="seconds"),
            "track": track,
            "task": session["task"],
            "most_rounds": session["rounds"],
            "a": a,
            "b": test.get("b"),
            "verdict": "unfinished",
            "luck": None,
        }
        log.append(entry)
    elif not result or entry.get("over"):
        return False
    if result:
        entry.update({k: result[k] for k in ("verdict", "right", "rounds", "luck", "check_step")})
        entry["over"] = True
    return True


def knows(log: list[dict], seal: str) -> bool:
    return any(e["seal"] == seal for e in log)


def together(log: list[dict], seal: str | None, now: datetime) -> dict[str, Any]:
    """All tests of the last 30 days as one question: how often luck alone would give at least one
    finding among so many, and whether the finding of the test `seal` stands among them.

    One test ends as soon as it is clear. ABX with at most 25 rounds is then at 1 in 128 at best,
    which is not enough among ten; a longer one gets there when its first answers are all right
    (8 with at most 40 rounds, 1 in 256; 9 with 60, 1 in 512). What helps is the same test again:
    tests of the same two settings count together.
    # SOURCE: public | Holm 1979, "A simple sequentially rejective multiple test procedure"
    # SOURCE: public | Fisher 1932, the sum of the logarithms of independent chances
    """
    begun = [e for e in log if _age(e, now) <= COUNTED]
    n, stand = len(begun), set()
    luck = _with_the_same_two(begun)
    for rank, name in enumerate(sorted(luck, key=lambda s: luck[s][0])):
        if luck[name][0] > ALPHA / (n - rank):
            break
        stand.add(name)
    this = next((e for e in begun if e["seal"] == seal), None)
    return {
        "tests": n,
        "given_up": sum(e.get("verdict") == "unfinished" and e["seal"] != seal for e in begun),
        "found": sum(e.get("verdict") in FOUND for e in begun),
        "by_luck": round(1 - (1 - ALPHA) ** n, 4),
        "same_two": luck[seal][1] if this else 0,
        "same_two_luck": luck[seal][0] if this else None,
        "stands": seal in stand if this and this.get("verdict") in FOUND else None,
    }


def _with_the_same_two(tests: list[dict]) -> dict[str, tuple[float, int]]:
    """For each test: the chance that luck alone does as well as this one and all those before it
    that compare the same two in the same way; and how many these are. One that was given up
    counts as if it had shown nothing. In votes only those for the same one speak for it, and
    either one could have been it."""
    pairs: dict[str, dict[str, float]] = {}
    out = {}
    for e in tests:
        votes = e.get("task") == "preference"
        name = json.dumps([e.get("task"), e.get("a"), e.get("b")], sort_keys=True)
        pair = pairs.setdefault(name, {"tests": 0})
        pair["tests"] += 1
        side = e.get("verdict", "") if votes else "heard"
        if e.get("luck") is not None and (not votes or side in FOUND):
            own = min(1.0, max(e["luck"], 1e-300)) / (2 if votes else 1)
            pair[side] = pair.get(side, 0.0) - math.log(own)
        # The sum of k such logarithms, halved chi-square with 2k degrees of freedom: a closed form.
        k, total = int(pair["tests"]), pair.get(side, 0.0)
        term = share = math.exp(-total)
        for i in range(1, k):
            term *= total / i
            share += term
        out[e["seal"]] = (min(1.0, share * (2 if votes else 1)), k)
    return out


def _age(entry: dict, now: datetime) -> timedelta:
    try:
        at = datetime.fromisoformat(entry["at"])
    except (KeyError, TypeError, ValueError):
        return timedelta()
    return now - (at if at.tzinfo else at.replace(tzinfo=UTC))
