# SPDX-License-Identifier: MIT
"""host.py against the fake host: one command runs once, sessions, stale states, the event stream."""

import threading

import pytest

from zeeflow_player import player
from zeeflow_player.host import HostClient, HostRefused, HostUnreachable
from zeeflow_player.player import (
    Next,
    Pause,
    PlayerError,
    PlayNew,
    Prev,
    QueueAddBulk,
    QueuePlay,
    Resume,
    Seek,
    SetDsp,
    SetVolume,
    Stop,
    SwitchOutput,
    TakeControl,
)
from zeeflow_player.state import PlayerState

from .fake_host import FakeHost
from .fakes import FakeDownloads, FakePersist, follow, wait_idle


@pytest.fixture
def host():
    h = FakeHost()
    yield h
    h.close()


@pytest.fixture
def client(host):
    c = HostClient(host.url, client_name="test player")
    c.info = host.info()
    c.refresh()
    return c


def track(n):
    return {"id": n, "name": f"T{n}", "duration": 200}


def item(n):
    return {"item_id": f"i-{n}", "url": f"http://192.168.1.20:8878/t/{n}.flac", "duration_s": 200}


# --- the client ---


def test_a_lost_answer_does_not_run_the_command_twice(host, client):
    client.claim()
    host.drop_answers = 1
    client.load(item(1))
    assert len(host.loaded) == 1
    assert client.latest["state"] == "loading"


def test_no_host_is_an_error_with_a_reason(host):
    with pytest.raises(HostUnreachable, match="HOST_URL"):
        HostClient(None).refresh()
    with pytest.raises(HostUnreachable):
        HostClient("http://127.0.0.1:1").refresh()


def test_the_token_is_sent(host):
    host.token = "a-token"
    HostClient(host.url, token="a-token").refresh()
    with pytest.raises(HostRefused) as e:
        HostClient(host.url).refresh()
    assert e.value.code == "unauthorized"


def test_commands_need_a_session_but_stop_and_quieter_do_not(host, client):
    with pytest.raises(HostRefused) as e:
        client.load(item(1))
    assert e.value.code == "superseded"
    client.stop()
    client.set_volume("speakers", -40, None)
    assert host.calls == [("stop",), ("volume", "speakers", -40)]


def test_a_moved_queue_is_read_again_and_the_command_repeated(host, client):
    client.claim()
    host.revision = 7  # the client still knows 0
    client.load(item(1))
    assert len(host.loaded) == 1


def test_a_restarted_host_is_claimed_again_but_another_player_is_left_alone(host, client):
    saved = []
    client.on_session = saved.append
    client.claim()
    host.restart()
    client.load(item(1))
    assert len(host.loaded) == 1
    assert saved[-1] == client.session_id == host.session["session_id"]
    host.somebody_takes_over()
    with pytest.raises(HostRefused) as e:
        client.load(item(2))
    assert e.value.code == "superseded"
    assert len(host.loaded) == 1
    with pytest.raises(HostRefused) as e:
        client.claim()
    assert e.value.code == "session_held"


def test_an_older_state_never_replaces_a_newer_one(host, client):
    old = client.latest
    client.stop()
    new = client.latest
    client.note(old)
    assert client.latest is new
    host.restart()  # a new start counts from 0 again
    client.refresh()
    assert client.latest["boot_id"] != new["boot_id"]


def test_the_event_stream_brings_every_change_and_ends_with_the_host(host, client):
    seen, ended = [], threading.Event()

    def watch():
        try:
            for status in client.events():
                seen.append(status["state"])
                if len(seen) == 1:
                    first.set()
        except HostUnreachable:
            pass
        ended.set()

    first = threading.Event()
    threading.Thread(target=watch, daemon=True).start()
    assert first.wait(2)
    host.starts()
    for _ in range(100):
        if seen[-1] == "playing":
            break
        ended.wait(0.02)
    assert (seen[0], seen[-1]) == ("stopped", "playing")
    host.restart()
    assert ended.wait(3)


def test_the_event_stream_names_the_session_once_there_is_one(host, client):
    """While it is open the host does not give our session away."""
    threading.Thread(target=lambda: [None for _ in client.events()], daemon=True).start()
    wait = threading.Event()
    for _ in range(100):
        if host.streams:
            break
        wait.wait(0.02)
    client.claim()
    for _ in range(150):
        if len(host.streams) > 1:
            break
        wait.wait(0.02)
    assert host.streams == [None, client.session_id]


# --- the core and a host in trouble ---


@pytest.fixture
def core(host, client):
    c = player.PlayerCore(host=client, downloads=FakeDownloads(), persist=FakePersist())
    c.queue = [track(i) for i in (1, 2, 3)]
    player.seed_entry_ids(c.queue)
    c.active_index = 0
    c._publish()
    c.start()
    return c


def start(core, host):
    core.run(Resume())
    wait_idle(core)
    host.starts()
    assert follow(core)["mode"] == PlayerState.PLAYING


def test_a_track_the_host_cannot_play_is_marked_and_skipped(core, host):
    core.run(Resume())
    wait_idle(core)
    host.fails("bad_audio")
    snap = follow(core)
    assert snap["queue"][0]["unavailable"]
    assert (snap["active_index"], len(host.loaded)) == (1, 2)
    assert snap["host_fault"] is None


@pytest.mark.parametrize(
    "code", ["output_lost", "output_unavailable", "fetch_failed", "dsp_failed"]
)
def test_a_fault_of_the_host_stops_and_costs_no_track(core, host, code):
    start(core, host)
    host.fails(code)
    snap = follow(core)
    assert snap["mode"] == PlayerState.STOPPED
    assert snap["host_fault"]["code"] == code
    assert not any(t.get("unavailable") for t in snap["queue"])
    assert len(host.loaded) == 1  # no skipping through the queue
    core.run(Resume())  # the user tries again
    wait_idle(core)
    host.starts()
    assert follow(core)["host_fault"] is None


def test_a_refused_load_is_shown_and_costs_no_track(core, host):
    host.refuse["load"] = (503, "output_unavailable")
    core.run(Resume())
    wait_idle(core)
    snap = core.snapshot
    assert snap["mode"] == PlayerState.STOPPED
    assert snap["host_fault"]["code"] == "output_unavailable"
    assert not snap["queue"][0].get("unavailable")


def test_an_outage_keeps_the_play_and_the_next_state_tells(core, host):
    core.downloads.cached |= {1, 2}
    start(core, host)
    core.run(player._HostDown(failure=HostUnreachable("no answer")))
    assert core.snapshot["host_fault"]["code"] == "host_unreachable"
    assert core.snapshot["mode"] == PlayerState.PLAYING
    host.ends()  # it played on without us
    snap = follow(core)
    assert snap["host_fault"] is None
    assert snap["active_index"] == 1
    assert len(host.loaded) == 1


@pytest.mark.parametrize(
    "command", [PlayNew(meta=track(9)), QueueAddBulk(tracks=[track(9)], play=True)]
)
def test_a_play_while_the_host_is_away_leaves_the_saved_queue(core, host, command):
    start(core, host)
    host.close()
    with pytest.raises(PlayerError) as e:
        core.run(command)
    assert e.value.code == "host_unreachable"
    assert [t["id"] for t in core.snapshot["queue"]] == [1, 2, 3]
    assert core.persist.saved_queues == []


def test_a_restarted_host_has_stopped_and_nothing_starts_by_itself(core, host):
    start(core, host)
    host.restart()
    snap = follow(core)
    assert snap["mode"] in (PlayerState.STOPPED, PlayerState.IDLE)
    assert snap["active_index"] == 0
    assert len(host.loaded) == 1


def test_another_player_is_never_pushed_aside_without_a_yes(core, host):
    start(core, host)
    host.somebody_takes_over("kitchen")
    follow(core)
    calls = list(host.calls)
    for cmd in (Pause(), QueuePlay(index=2), SwitchOutput(name="headphones")):
        with pytest.raises(PlayerError) as e:
            core.run(cmd)
        assert (e.value.status, e.value.code) == (409, "session_held")
    assert host.calls == calls
    core.run(TakeControl())
    core.run(Pause())
    assert host.state == "paused"


def test_stop_works_without_control(core, host):
    start(core, host)
    host.somebody_takes_over()
    core.run(Stop())
    assert host.state == "stopped"


def test_the_status_says_when_a_track_is_loading(core, host, client):
    def loading():
        ui = player.make_ui_state(core.snapshot, client)
        return ui["state"], ui["loading"]

    assert loading() == ("0", False)
    core.run(Resume())
    wait_idle(core)
    assert loading() == ("2", True)
    host.starts()
    follow(core)
    assert loading() == ("2", False)
    host.state = "loading"  # the host loads the same track again, after a seek for example
    host._moved()
    follow(core)
    assert loading() == ("2", True)
    core.run(Pause())
    assert loading() == ("1", False)


# --- volume ---


def test_louder_needs_the_level_the_user_saw_and_small_steps(core, host):
    def refused(**kw):
        with pytest.raises(PlayerError) as e:
            core.run(SetVolume(expect_output="speakers", **kw))
        return e.value.code

    assert refused(value=-12, from_value=-20) == "level_moved"
    assert refused(value=-4, from_value=-16) == "step_too_large"
    assert refused(value=3, from_value=-16, allow_large_step=True) == "above_ceiling"
    assert host.named("volume") == []
    core.run(SetVolume(value=-12, expect_output="speakers", from_value=-16))
    core.run(SetVolume(value=-60, expect_output="speakers"))
    assert host.named("volume") == [("volume", "speakers", -12), ("volume", "speakers", -60)]


def test_a_level_never_lands_on_another_output(core, host):
    core.run(SwitchOutput(name="headphones"))
    with pytest.raises(PlayerError) as e:
        core.run(SetVolume(value=-20, expect_output="speakers"))
    assert e.value.status == 409
    assert host.named("volume") == []


# --- the host's DSP ---


def test_a_dsp_choice_changes_only_what_is_named(core, host, client):
    core.run(SetDsp(output="speakers", choose={"shaper": "shaped"}, when="now"))
    assert host.calls[-1] == ("dsp", "speakers", {"shaper": "shaped"}, "now")
    ui = player.make_ui_state(core.snapshot, client)
    assert ui["dsp"] == {"chosen": {"shaper": "shaped"}, "pending": False}


@pytest.mark.parametrize(
    ("option", "status", "code"),
    [("gone", 404, "no_such_option"), ("fifth", 409, "option_refused")],
)
def test_a_refused_dsp_choice_is_an_answer_and_no_fault(core, host, option, status, code):
    with pytest.raises(PlayerError) as e:
        core.run(SetDsp(output="speakers", choose={"shaper": option}, when="next_track"))
    assert (e.value.status, e.value.code) == (status, code)
    assert core.snapshot["host_fault"] is None
    assert host.named("dsp") == []


# --- an output that plays from the target's memory ---


def test_what_cannot_reach_the_target_is_refused_and_changes_nothing(core, host):
    start(core, host)
    for name in ("pause", "seek", "volume"):
        host.refuse[name] = (409, "out_of_reach")
    for cmd in (Pause(), Seek(position=9), SetVolume(value=-60, expect_output="speakers")):
        with pytest.raises(PlayerError) as e:
            core.run(cmd)
        assert (e.value.status, e.value.code) == (409, "out_of_reach")
    snap = core.snapshot
    assert (snap["mode"], snap["host_fault"]) == (PlayerState.PLAYING, None)
    assert core.host.level("speakers") == -16


def test_the_status_says_which_output_still_plays_after_a_stop_and_a_switch(core, host, client):
    start(core, host)
    assert player.make_ui_state(core.snapshot, client)["plays_on"] == {}
    host.plays_on = {"speakers": 120}
    core.run(Stop())
    core.run(SwitchOutput(name="headphones"))
    ui = player.make_ui_state(core.snapshot, client)
    assert (ui["state"], ui["active_output"]) == ("0", "headphones")
    assert ui["plays_on"] == {"speakers": 120}


def test_a_play_on_a_target_that_still_plays_stops_and_skips_nothing(core, host):
    core.run(Resume())
    wait_idle(core)
    host.fails("out_of_reach")
    snap = follow(core)
    assert (snap["mode"], snap["host_fault"]["code"]) == (PlayerState.STOPPED, "out_of_reach")
    assert "amplifier" in snap["host_fault"]["reason"]
    assert not any(t.get("unavailable") for t in snap["queue"])
    assert len(host.loaded) == 1


STILL = "the target plays from its memory, for about 26 s more, and takes no other stream"


def banner(core):
    fault = core.snapshot["host_fault"]
    return (fault["code"], fault["reason"]) if fault else None


def plays_on(core, client):
    return player.make_ui_state(core.snapshot, client)["plays_on"]


def test_after_a_stop_the_status_says_what_plays_on_and_nothing_is_a_fault(core, host, client):
    start(core, host)
    host.plays_on = {"speakers": 298}
    core.run(Stop())
    assert core.snapshot["mode"] == PlayerState.STOPPED
    assert (plays_on(core, client), banner(core)) == ({"speakers": 298}, None)
    host.plays_on = {}
    host._moved()
    follow(core)
    assert plays_on(core, client) == {}


def test_a_play_refused_because_the_target_still_plays_leaves_no_gap(core, host, client):
    start(core, host)
    host.plays_on = {"speakers": 30}
    core.run(Stop())
    core.run(Resume())
    wait_idle(core)
    assert plays_on(core, client) == {"speakers": 30}  # the load was accepted, it still sounds
    host.plays_on = {"speakers": 26}
    host._stop("error")
    host.says("out_of_reach", STILL)
    follow(core)
    assert core.snapshot["mode"] == PlayerState.STOPPED
    text = f"T{STILL[1:]}. Turn it down at the amplifier."
    assert banner(core) == ("out_of_reach", text)
    assert plays_on(core, client) == {"speakers": 26}
    host.plays_on = {}  # over: the fault goes by itself, though the host still has its last_error
    host._moved()
    follow(core)
    assert banner(core) is None
    follow(core)
    assert banner(core) is None


def test_while_the_target_plays_from_its_memory_no_other_track_starts(core, host):
    start(core, host)
    host.plays_on = {"speakers": 60}
    host._moved()
    before, loads = follow(core), len(host.loaded)
    for cmd in (
        Next(),
        Prev(),
        QueuePlay(index=2),
        PlayNew(meta=track(88)),
        QueueAddBulk(tracks=[track(99)], play=True),
    ):
        with pytest.raises(PlayerError, match="Press Stop first") as e:
            core.run(cmd)
        assert (e.value.status, e.value.code) == (409, "out_of_reach")
    snap = follow(core)
    assert (snap["mode"], snap["host_fault"]) == (PlayerState.PLAYING, None)
    assert snap["active_index"] == before["active_index"] == 0
    assert [t["id"] for t in snap["queue"]] == [t["id"] for t in before["queue"]]
    assert (len(host.loaded), host.named("stop")) == (loads, [])
    host.plays_on = {}  # over, and the player has not heard of it yet: it asks
    core.run(QueuePlay(index=2))
    wait_idle(core)
    assert len(host.loaded) == loads + 1


@pytest.mark.parametrize("restarted", [True, False])
def test_after_a_stop_a_play_is_tried_while_the_target_seems_to_play_on(core, host, restarted):
    start(core, host)
    host.plays_on = {"speakers": 60}
    core.run(Stop())
    core.run(QueuePlay(index=2))
    wait_idle(core)
    assert len(host.loaded) == 2
    if restarted:
        host.starts()
    else:
        host.fails("out_of_reach")
    snap = follow(core)
    assert snap["active_index"] == 2
    if restarted:
        assert (snap["mode"], snap["host_fault"]) == (PlayerState.PLAYING, None)
    else:
        assert snap["mode"] == PlayerState.STOPPED
        assert snap["host_fault"]["code"] == "out_of_reach"


def test_only_the_code_counts_not_the_words(core, host):
    start(core, host)
    core.run(Stop())
    host.says("output_lost", STILL)
    follow(core)
    assert banner(core)[0] == "output_lost"
    assert "target is on" in banner(core)[1]


def test_an_error_that_comes_after_the_stop_is_shown_and_the_newest_wins(core, host):
    start(core, host)
    host.refuse["seek"] = (503, "busy")
    with pytest.raises(PlayerError):
        core.run(Seek(position=9))
    assert banner(core)[0] == "busy"
    host.says("output_lost", "the connection broke")
    follow(core)
    assert banner(core)[0] == "output_lost"
    host.refuse["volume"] = (503, "busy")
    with pytest.raises(PlayerError):
        core.run(SetVolume(value=-40, expect_output="speakers"))
    assert banner(core)[0] == "busy"
    del host.refuse["volume"]
    core.run(SetVolume(value=-40, expect_output="speakers"))
    assert banner(core)[0] == "output_lost"  # still true


def test_a_refused_commands_fault_goes_with_the_next_accepted(core, host):
    start(core, host)
    host.refuse["seek"] = (503, "busy")
    with pytest.raises(PlayerError):
        core.run(Seek(position=9))
    follow(core)
    assert banner(core)[0] == "busy"  # a new status is no accepted command
    core.run(Pause())
    assert banner(core) is None


def test_an_outage_hides_an_older_fault_only_while_it_lasts(core, host):
    start(core, host)
    core.run(Stop())
    host.says("output_lost", "the connection broke")
    follow(core)
    core.run(player._HostDown(failure=HostUnreachable("no answer")))
    assert banner(core)[0] == "host_unreachable"
    follow(core)
    assert banner(core)[0] == "output_lost"


def test_anothers_errors_are_not_ours(core, host):
    host.somebody_takes_over()
    host.says("fetch_failed", "404")
    follow(core)
    assert banner(core) is None
