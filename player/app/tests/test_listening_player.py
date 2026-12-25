# SPDX-License-Identifier: MIT
"""A blind test through the player: the real core, the real HostClient, the routes, and a fake host. The music waits
while the versions are made, the queue does not move, and every test is on the list, whatever becomes of it."""

import json

import pytest

from zeeflow_player import listening, player, routes_listening, state
from zeeflow_player.player import PlayerError, Resume
from zeeflow_player.state import PlayerState

from .fakes import follow
from .test_core import _open, playing, track


@pytest.fixture
def rig(monkeypatch):
    core, host, _, _ = playing([track(1), track(2)], cached={2})
    kept = {}
    monkeypatch.setattr(player, "core", core)
    monkeypatch.setattr(state, "host", core.host)
    monkeypatch.setattr(routes_listening.db, "get_setting", lambda key, default=None: kept.get(key))
    monkeypatch.setattr(
        routes_listening.db, "set_setting", lambda key, value: kept.update({key: value}) or True
    )
    yield core, host, kept
    while _open:
        _open.pop().close()


def prepare(**b):
    return routes_listening.prepare_test(state.ListeningRequest(b=b))


def act(do, **more):
    return routes_listening.act_in_test(state.ListeningAct(do=do, **more))


def test_the_music_waits_while_the_versions_are_made_and_the_queue_stands(rig):
    core, host, kept = rig
    queue = [e["id"] for e in core.queue]
    assert prepare(choose={"shaper": "shaped"})["stage"] == "ready"
    assert (host.state, follow(core)["mode"]) == ("paused", PlayerState.PAUSED)
    assert kept == {}, "nothing to write down before a test begins"
    act("begin", task="abx", rounds=16)
    assert follow(core)["mode"] == PlayerState.PLAYING
    act("listen", button="x")
    act("answer", button="a")
    act("close")
    assert follow(core)["mode"] == PlayerState.PAUSED
    assert ([e["id"] for e in core.queue], core.active_index) == (queue, 0)
    assert core.snapshot["host_fault"] is None
    core.run(Resume())
    assert (host.state, host.current) == ("playing", core._host_item["item_id"])


def test_a_test_is_written_down_when_it_begins_and_told_when_it_is_over(rig):
    _, _host, kept = rig
    prepare(volume_db=-0.5)
    begun = act("begin", task="abx", rounds=16)
    assert begun["log"] == [], "the test that is on is no news before it is over"
    (entry,) = json.loads(kept[routes_listening.SETTING])
    assert entry["verdict"] == "unfinished"
    assert entry["b"]["volume_db"] == -0.5
    assert entry["a"] == {"output": "speakers", "shaper": "flat"}
    over = act("answer", button="a")
    assert over["together"]["stands"] is True
    assert over["log"][0]["verdict"] == "heard"
    # The same two again: counted as one comparison.
    act("begin", task="abx", rounds=16)
    again = act("answer", button="b")["together"]
    assert (again["tests"], again["same_two"]) == (2, 2)
    assert again["same_two_luck"] < 0.001
    assert len(listening.load(kept[routes_listening.SETTING])) == 2
    # Nothing that says what was pressed is in the list.
    assert "button" not in kept[routes_listening.SETTING]


def test_the_list_says_what_a_was_made_with_and_not_what_is_chosen_by_now(rig):
    _, host, kept = rig
    prepare(volume_db=-0.5)
    host.shaper = "shaped"
    act("begin", task="abx", rounds=16)
    (entry,) = json.loads(kept[routes_listening.SETTING])
    assert entry["a"] == {"output": "speakers", "shaper": "flat"}


def test_a_refusal_has_its_reason_and_the_music_goes_on(rig):
    core, host, kept = rig
    with pytest.raises(PlayerError) as e:
        act("begin", task="abx", rounds=16)
    assert (e.value.status, e.value.code) == (409, "no_test")
    assert (host.state, follow(core)["mode"], kept) == ("playing", PlayerState.PLAYING, {})
    host.session = {"session_id": "s-other", "client_name": "kitchen"}
    with pytest.raises(PlayerError) as e:
        prepare()
    assert e.value.status == 409
    assert host.state == "playing"


def test_what_is_wrong_is_refused_before_it_reaches_the_host():
    for bad in ({"volume_db": 0.5}, {"volume_db": -30}, {"loud": 1}, {"choose": {"shaper": 3}}):
        with pytest.raises(ValueError, match="validation error"):
            state.ListeningRequest(b=bad)
    for bad in ({"do": "win"}, {"do": "answer", "button": "c"}, {"do": "begin", "seal": "x"}):
        with pytest.raises(ValueError, match="validation error"):
            state.ListeningAct(**bad)
