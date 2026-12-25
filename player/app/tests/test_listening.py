# SPDX-License-Identifier: MIT
"""listening.py: every test counts, also one that was given up; a finding among many has to be better than one alone."""

import json
import math
import random
from datetime import UTC, datetime, timedelta

import pytest

from zeeflow_player import listening

NOW = datetime(2026, 12, 24, 20, 0, tzinfo=UTC)


def a_test(seal, verdict=None, luck=None):
    result = verdict and {
        "verdict": verdict,
        "right": 14,
        "rounds": 16,
        "luck": luck,
        "check_step": 1,
    }
    session = {"seal": seal, "task": "abx", "rounds": 16}
    return {"session": session, "b": {"choose": {"filter": "x"}}, "result": result}


def many(*tests, at=NOW, same=()):
    """Tests of different settings; those whose number is in `same` compare one and the same two."""
    log = []
    for i, (verdict, luck) in enumerate(tests):
        listening.note(log, a_test(str(i)), "Track", at, a="same" if i in same else str(i))
        if verdict:
            listening.note(log, a_test(str(i), verdict, luck), "Track", at)
    return log


def test_a_test_is_written_down_when_it_begins_and_once():
    log = []
    assert not listening.note(log, {"session": None}, None, NOW)
    assert listening.note(log, a_test("s"), "One", NOW)
    assert not listening.note(log, a_test("s"), "Two", NOW)
    assert (log[0]["verdict"], log[0]["track"]) == ("unfinished", "One")
    assert listening.note(log, a_test("s", "heard", 0.01), "Two", NOW)
    assert not listening.note(log, a_test("s", "heard", 0.01), "Two", NOW)
    assert len(log) == 1
    assert log[0]["verdict"] == "heard"
    assert log[0]["track"] == "One"


def test_one_test_stands_by_itself_and_the_best_of_ten_does_not():
    one = listening.together(many(("heard", 0.04)), "0", NOW)
    assert one.pop("same_two_luck") == pytest.approx(0.04, rel=1e-12)
    assert one == {
        "tests": 1,
        "given_up": 0,
        "found": 1,
        "by_luck": 0.05,
        "same_two": 1,
        "stands": True,
    }
    ten = listening.together(many(("heard", 0.04), *[("not_heard", 0.6)] * 9), "0", NOW)
    assert ten["stands"] is False
    assert ten["by_luck"] == 0.4013
    assert listening.together(many(("heard", 0.004), *[("not_heard", 0.6)] * 9), "0", NOW)["stands"]


def test_a_test_that_was_given_up_counts():
    log = many((None, None), ("heard", 0.03))
    assert log[0]["a"] == "0"
    said = listening.together(log, "1", NOW)
    assert (said["tests"], said["given_up"], said["stands"]) == (2, 1, False)
    assert listening.together(log, "0", NOW)["given_up"] == 0  # the one that is on
    assert listening.together(log, "0", NOW)["stands"] is None


def test_old_tests_are_kept_but_not_counted():
    log = many(*[("not_heard", 0.5)] * 9, at=NOW - timedelta(days=31))
    listening.note(log, a_test("new", "heard", 0.04), None, NOW)
    assert listening.together(log, "new", NOW)["stands"] is True


def test_a_damaged_list_is_an_empty_one_and_a_long_one_is_cut():
    for text in (None, "", "{", "{}", "3", '[1, null, {"at": "x"}]'):
        assert listening.load(text) == []
    log = many(*[("not_heard", 0.5)] * (listening.KEPT + 5))
    assert len(listening.load(listening.dump(log))) == listening.KEPT
    assert (
        listening.together(
            [{"seal": "x", "at": "no date", "verdict": "heard", "luck": 0.01}], "x", NOW
        )["tests"]
        == 1
    )


def test_the_same_test_again_makes_a_finding_stand():
    """A test ends as soon as it is clear, so one alone hardly ever has less luck than 1 in 128."""
    nulls = [("not_heard", 0.6)] * 9
    log = many(*nulls, ("heard", 0.0078), ("heard", 0.0078), same=(9, 10))
    assert listening.together(log, "9", NOW)["stands"] is False
    again = listening.together(log, "10", NOW)
    # Fisher for two: q (1 - ln q), q the product.
    q = 0.0078**2
    assert again["same_two_luck"] == pytest.approx(q * (1 - math.log(q)), rel=1e-9)
    assert (again["same_two"], again["stands"], again["tests"]) == (2, True, 11)
    other = many(*nulls, ("heard", 0.0078), ("heard", 0.0078))
    assert listening.together(other, "10", NOW)["stands"] is False, "two different comparisons"
    luckless = many(("not_heard", 0.9), ("not_heard", 0.7), ("heard", 0.04), same=(0, 1, 2))
    assert listening.together(luckless, "2", NOW)["stands"] is False, (
        "not heard before counts against it"
    )
    given_up = many((None, None), ("heard", 0.0078), same=(0, 1))
    assert listening.together(given_up, "1", NOW)["same_two_luck"] > 0.04


def test_votes_against_each_other_do_not_add_up():
    def votes(*tests):
        log = many(*tests, same=range(9))
        for e in log:
            e["task"] = "preference"
        return listening.together(log, str(len(tests) - 1), NOW)

    assert votes(("prefers_a", 0.01))["same_two_luck"] == pytest.approx(0.01, rel=1e-9)
    assert votes(("prefers_b", 0.01), ("prefers_a", 0.01))["same_two_luck"] > 0.05
    assert votes(("prefers_a", 0.01), ("prefers_a", 0.01))["same_two_luck"] < 0.001


def test_who_hears_nothing_and_makes_ten_tests_is_seldom_told_a_finding_stands():
    """10 tests by a listener who guesses, 4000 times. Told alone, one of ten is 'heard' in about 40 %;
    counted together at most 5 %."""
    draw = random.Random(4)
    alone = stands = stubborn = 0
    for _ in range(4000):
        log = many(
            *[("heard", p) if (p := draw.random()) <= 0.05 else ("not_heard", p) for _ in range(10)]
        )
        alone += any(e["verdict"] == "heard" for e in log)
        stands += any(listening.together(log, e["seal"], NOW)["stands"] for e in log)
        for e in log:  # the same two ten times, told of whenever it stands
            e["a"] = "same"
        stubborn += any(listening.together(log[: i + 1], str(i), NOW)["stands"] for i in range(10))
    assert 0.37 < alone / 4000 < 0.43
    assert 0.035 < stands / 4000 < 0.06, stands / 4000
    print(f"the same two again and again, looked at each time: {stubborn / 4000:.4f}")
    assert stubborn / 4000 < 0.11, "about twice as often, and the page of the docs says so"


def test_the_list_survives_the_way_to_the_database():
    log = many(("heard", 0.01))
    assert listening.load(listening.dump(log)) == json.loads(json.dumps(log))
