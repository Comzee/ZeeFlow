# SPDX-License-Identifier: MIT
"""core/listening-test.js: what the page says. A layman reads these sentences and nothing else, so each verdict
is checked for what it claims and for what it must not claim. Runs under node, skipped without it."""

import json
import shutil
import subprocess
from pathlib import Path

import pytest

CORE = Path(__file__).resolve().parent.parent / "src" / "zeeflow_player" / "static" / "core"

pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="needs node")

SPOT = {"db": 3.0, "hz": 12500.0, "at_s": 71.2}
STEPS = [
    {"kind": "level", "size": 1.5, "over_db": 20},
    {"kind": "level", "size": 0.5, "over_db": 11},
]
LENGTHS = [
    {"rounds": n, k: v, "preference": v}
    for n, finds in (
        (16, [0.1, 0.43, 0.8, 0.99]),
        (25, [0.2, 0.52, 0.95, 1]),
        (40, [0.3, 0.81, 1, 1]),
    )
    for k, v in (("abx", {"guesser": 0.05, "finds": finds, "mean_rounds": [9] * 4}),)
]


def run_node(tmp_path, body: str, **given):
    script = tmp_path / "run.mjs"
    script.write_text(
        f"import * as t from {json.dumps((CORE / 'listening-test.js').as_uri())};\n"
        + "".join(f"const {k} = {json.dumps(v)};\n" for k, v in given.items())
        + f"console.log(JSON.stringify({body}));\n"
    )
    res = subprocess.run(["node", str(script)], capture_output=True, text=True, check=True)
    return json.loads(res.stdout)


def over(verdict, task="abx", **more):
    result = {
        "verdict": verdict, "right": 9, "rounds": 16, "luck": 0.4, "share": {"low": 0.33, "high": 0.77},
        "heard_share": {"low": 0, "high": 0.54}, "check_step": 1, "says_nothing": False, "swapped": False,
    }  # fmt: skip
    return {"session": {"task": task}, "report": {"steps": STEPS}, "result": {**result, **more}}


def said(tmp_path, test):
    r = run_node(tmp_path, "t.resultText(test)", test=test)
    return " ".join([r["head"], *filter(None, r["lines"])])


def test_heard_gives_the_luck_and_does_not_say_better(tmp_path):
    text = said(tmp_path, over("heard", right=13, luck=0.0106, share={"low": 0.56, "high": 0.96}))
    assert "13 of 16 right" in text
    assert "in 1 of 100 such tests" in text
    assert "56 % of the time" in text
    assert "not which of the two is better" in text
    assert '"0.5 dB softer"' in text
    rare = said(tmp_path, over("heard", right=16, luck=1.53e-5))
    assert "less than once in 65,359 such tests" in rare


def test_not_heard_never_claims_that_there_is_nothing(tmp_path):
    text = said(tmp_path, over("not_heard"))
    assert "no more than 77 %" in text
    assert "at most 54 %" in text
    assert "does not show: that there is no difference" in text
    dead = said(tmp_path, over("not_heard", says_nothing=True, check_step=None))
    assert "shows nothing" in dead
    assert "What it shows" not in dead
    assert "mixed up the names" in said(tmp_path, over("not_heard", right=1, swapped=True))


def test_votes_are_told_as_votes(tmp_path):
    a = said(tmp_path, over("prefers_a", "preference", right=14, luck=0.004))
    b = said(tmp_path, over("prefers_b", "preference", right=2, luck=0.004))
    none = said(tmp_path, over("no_preference", "preference"))
    assert "A, the present setting, better: 14 of 16" in a
    assert "B better: 14 of 16" in b
    assert "less than once in 250 such tests" in b
    assert "right" not in none
    assert "does not show that the two sound the same" in none
    assert a.count("In the check") == b.count("In the check") == none.count("In the check") == 1


def test_a_test_left_alone_says_why_it_ended(tmp_path):
    text = said(tmp_path, {**over("unfinished"), "left_alone": True})
    assert "ended by itself: this shows nothing" in text
    assert "10 minutes" in text


def test_two_rules_for_loudness_that_do_not_agree_are_told(tmp_path):
    def says(left_lu):
        return run_node(tmp_path, "t.unevenText(r)", r={"left_lu": left_lu})

    assert "B comes out 0.27 dB louder" in says(0.27)
    assert "B comes out 0.20 dB softer" in says(-0.2)
    assert says(0.19) == says(-0.1) == says(None) == ""


def test_given_up_shows_nothing_even_when_it_looked_good(tmp_path):
    text = said(tmp_path, over("unfinished", right=9, rounds=9, luck=0.002))
    assert "shows nothing" in text
    assert "9" not in text


def report(**more):
    base = {
        "same": False,
        "to_s": 75.0,
        "music_db": 3.0,
        "worst_db": 3.0,
        "best_share": 0.97,
        "noise": SPOT,
        "burst": None,
        "level": SPOT,
    }
    return {**base, **more}


def test_the_outlook_warns_before_an_evening_is_wasted(tmp_path):
    cases = [
        report(same=True, worst_db=None),
        report(same=False, worst_db=None, level=None, noise=None),
        report(worst_db=-14.2, best_share=0.5, level={**SPOT, "db": -14.2}, noise=None),
        report(worst_db=0.4, best_share=0.6),
        report(level={**SPOT, "db": -3}, worst_db=20, noise={**SPOT, "db": 20}),
        report(),
    ]
    got = run_node(tmp_path, "cases.map(t.outlook)", cases=cases)
    assert [g["level"] for g in got] == ["none", "edge", "none", "edge", "edge", "plain"]
    assert "bit for bit" in got[0]["head"]
    assert "5 of 100" in got[0]["text"]
    assert "only end" not in got[0]["text"]
    assert "no figure" in got[1]["head"]
    assert "not the same bit for bit" in got[1]["text"]
    assert "by 14 dB" in got[2]["head"]
    assert "1:11, near 12.5 kHz" in got[2]["text"]
    assert "60 %" in got[3]["text"]
    assert "phase" in got[4]["text"]


def test_a_noise_floor_is_not_told_as_a_difference_in_the_music(tmp_path):
    gap = {"db": 9.0, "hz": 3500.0, "at_s": 75.2}
    cases = [
        report(level=gap, worst_db=9, music_db=-6.4),
        report(level=gap, worst_db=9, music_db=2),
    ]
    got = run_node(tmp_path, "cases.map(t.outlook)", cases=cases)
    assert "not in the music" in got[0]["head"]
    assert "threshold by 6.4 dB" in got[0]["text"]
    assert "silence before the passage" in got[1]["text"]
    assert "3.5 kHz" not in got[1]["text"]
    high = run_node(tmp_path, "t.outlook(r)", r=report(level={**SPOT, "hz": 17100.0}, noise=None))
    assert "17.1 kHz" in high["text"]
    assert "many adults" in high["text"]


def test_a_length_is_told_with_its_odds_and_the_right_one_is_proposed(tmp_path):
    text = run_node(tmp_path, "t.lengthText(l[2]) + '. ' + t.oddsText(l[2], 'abx')", l=LENGTHS)
    assert "At most 40 rounds, up to 17 minutes" in text
    assert "found in 81 of 100 tests" in text
    shares = [0.5, 0.65, 0.75, 0.85, 0.99]
    assert run_node(tmp_path, "s.map((x) => t.bestLength(l, x))", l=LENGTHS, s=shares) == [
        40,
        40,
        40,
        16,
        16,
    ]


def test_b_is_told_in_the_names_of_the_page(tmp_path):
    b = {"choose": {"filter": "f1"}, "leave_out": ["room"], "limiter": None, "volume_db": -0.5}
    assert run_node(tmp_path, "[t.changeText(b, {f1: 'Short'}), t.changeText({}, {})]", b=b) == [
        "Short; without room; 0.5 dB softer",
        "the same as A (a test of the test itself)",
    ]


def test_several_tests_are_warned_about(tmp_path):
    g = {
        "tests": 10,
        "given_up": 2,
        "found": 1,
        "by_luck": 0.4013,
        "same_two": 2,
        "same_two_luck": 0.004,
        "stands": False,
    }
    texts = run_node(
        tmp_path,
        "[1, 0, 2].map((i) => t.togetherText([g, {...g, stands: true}, {...g, tests: 1}][i]))",
        g=g,
    )
    assert "still stands" in texts[0]
    assert texts[2] == ""
    assert "2 of them given up" in texts[1]
    assert "40 of 100" in texts[1]
    assert "does not stand yet" in texts[1]
    assert "The 2 tests of these same two" in texts[0]
    assert "less than once in 250" in texts[0]


def test_a_press_during_a_poll_waits_and_is_not_dropped(tmp_path):
    body = """await (async () => {
        const turns = t.oneByOne(), done = [];
        const job = (name, ms, fails) => () => new Promise((yes, no) => {
            done.push(`${name} begins`);
            setTimeout(() => { done.push(name); (fails ? no : yes)(name); }, ms);
        });
        const all = [job('poll', 30, true), job('press', 1), job('give up', 1), job('close', 1)];
        const ends = Promise.allSettled(all.map(turns.run));
        const busy = turns.idle();
        const said = (await ends).map((e) => e.status);
        return { done, said, busy, idle: turns.idle() };
    })()"""
    got = run_node(tmp_path, body)
    names = ["poll", "press", "give up", "close"]
    assert got["done"] == [x for n in names for x in (f"{n} begins", n)]
    assert got["said"] == ["rejected", "fulfilled", "fulfilled", "fulfilled"]
    assert (got["busy"], got["idle"]) == (False, True)


# As much of a page as the dialog needs: every part of it is one object, and there is one button.
PAGE = """
const element = () => ({
    dataset: {}, listeners: {}, setAttribute() {}, append() {}, remove() {}, focus() {}, showModal() {}, hidden: false, disabled: false,
    addEventListener(name, f) { this.listeners[name] = f; },
    close(value) { this.returnValue = value; this.listeners.close?.(); },
    parts: {}, querySelector(q) { return (this.parts[q] ??= Object.assign(element(), { value: q.includes('task') ? 'abx' : 16 })); },
    querySelectorAll(q) { return q.startsWith('button') ? [pad].filter((b) => !b.disabled) : []; },
});
const pad = element(), made = [], wait = (ms) => new Promise((r) => setTimeout(r, ms));
Object.assign(globalThis, {
    document: { createElement: () => { const e = element(); made.push(e); return e; }, body: { append() {} }, activeElement: null, cookie: '' },
    CSS: { escape: (x) => x }, location: { pathname: '/', reload() {} }, window: globalThis,
});
"""


def test_the_buttons_come_back_when_escape_was_pressed_behind_a_press(tmp_path):
    """The press that begins the test is on its way, Escape asks whether to end it, and the answer is "Go on"."""
    test = {
        "stage": "rounds", "playing": True, "progress": None, "why": None, "left_alone": False, "leave_out": [], "limiters": [], "lengths": LENGTHS,
        "b": {}, "result": None,
        "report": {"steps": STEPS, "from_s": 1, "to_s": 9, "same": True, "best_share": 0.5, "left_db": 0, "left_lu": 0, "down_db": [0, 0], "looked_at": 1},
        "session": {"task": "abx", "rounds": 16, "round": 1, "step": None, "seal": "s", "button": "x", "heard": False, "may_answer": False, "last_right": None},
    }  # fmt: skip
    body = (
        "await (async () => {"
        + PAGE
        + """
        const asked = [];
        let begun = false;
        globalThis.fetch = async (url, o = {}) => {
            asked.push(o.method || 'GET');
            const begins = o.method === 'POST';
            if (begins) await wait(60);
            begun ||= begins;
            return new Response(JSON.stringify(begun ? test : { ...test, stage: 'ready', session: null }), { headers: { 'Content-Type': 'application/json' } });
        };
        const page = t.initListeningTest({ toast() {} });
        await page.open({ label: 'DAC' });
        const box = made[0], b = { ...pad, dataset: { act: 'begin' } };
        box.listeners.click({ target: { closest: () => b } });
        const during = pad.disabled;
        box.listeners.cancel({ preventDefault() {} });
        await wait(500);
        const question = made.find((e) => e.className === 'ask');
        question.close('');
        const before = asked.length;
        await wait(700);
        return { during, after: pad.disabled, polls: asked.length - before, says: box.parts['[data-part="body"]'].innerHTML };
    })().then((r) => { console.log(JSON.stringify(r)); process.exit(0); })"""
    )
    got = run_node(tmp_path, body, test=test)
    assert (got["during"], got["after"]) == (True, False)
    assert got["polls"] >= 2
    # what was pressed is not heard yet, and until then no answer is taken
    assert "X is on its way" in got["says"]
    assert got["says"].count('aria-busy="true"') == 1


def test_the_window_closes_only_when_the_host_has_let_go(tmp_path):
    body = """await Promise.all(cases.map(async ([answers, ends]) => {
        const sent = [];
        let on = true;
        const act = async (x) => { sent.push(x.do); if (ends) on = false; return answers.shift(); };
        return [await t.letGo(act, () => on), sent];
    }))"""
    both = ["give_up", "close"]
    # the last: the test had ended by itself, so giving it up was refused
    cases = [[[True, True], True], [[False], False], [[True, False], True], [[False, True], True]]
    assert run_node(tmp_path, body, cases=cases) == [
        [True, both],
        [False, ["give_up"]],
        [False, both],
        [True, both],
    ]


def test_no_press_looks_different_from_another():
    """Nothing on the page may tell X from A or B: the page never learns it, and it treats every press alike."""
    text = (CORE / "listening-test.js").read_text()
    assert text.count("PRESS_MS") == 2, "one time for all presses"
    assert "hidden" not in text.split("function round()")[1].split("function over()")[0].replace(
        "hidden>", ""
    ).replace(".hidden", "")
    assert "console." not in text
