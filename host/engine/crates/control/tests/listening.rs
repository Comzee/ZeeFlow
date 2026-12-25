// SPDX-License-Identifier: MIT
//! The listening test over HTTP and the fake engine: what a client sees, and that nobody sees what is hidden.
mod common;
use common::*;
use engine_control::json::Value;
use std::time::Instant;

const PATH: &str = "/v1/listening-test";
const B: &str = r#""b":{"choose":{"shaper":"tpdf"}}"#;

fn ready(rig: &Rig, c: &Client) -> Value {
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "abc", r#","start":{"item_id":"a","play":true}"#)));
    let v = ok(rig.call("PUT", PATH, &c.body(B)));
    assert_eq!((text(&v, "stage"), text(&v, "progress.doing"), get(&v, "report")), ("preparing", "making version A", &Value::Null));
    rig.engine().advance(1.0);
    let v = rig.get(PATH);
    assert_eq!((text(&v, "stage"), num(&v, "report.from_s"), text(&v, "report.steps.0.kind"), text(&v, "b.choose.shaper")), ("ready", 30.0, "level", "tpdf"));
    v
}

fn act(rig: &Rig, c: &Client, what: &str) -> Value {
    ok(rig.call("POST", PATH, &c.body(what)))
}

/// Without what is new at every start whatever happens: the seal, and the names of host and session.
fn blank(v: Value) -> Value {
    match v {
        Value::Obj(f) => Value::Obj(f.into_iter().filter(|(n, _)| !["seal", "boot_id", "session_id"].contains(&n.as_str())).map(|(n, v)| (n, blank(v))).collect()),
        Value::Arr(a) => Value::Arr(a.into_iter().map(blank).collect()),
        v => v,
    }
}

#[test]
fn a_whole_test() {
    let rig = Rig::new();
    let c = Client::new(rig.session("page"));
    assert_eq!(text(&rig.get(PATH), "stage"), "none");
    refused(rig.call("POST", PATH, &c.body(r#""do":"listen","button":"x""#)), 409, "no_test");
    ready(&rig, &c);
    let v = act(&rig, &c, r#""do":"begin","task":"abx","rounds":16"#);
    assert_eq!((text(&v, "stage"), num(&v, "session.step"), num(&v, "session.round"), text(&v, "session.button")), ("check", 0.0, 1.0, "a"));
    let seal = text(&v, "session.seal").to_string();
    assert_eq!(seal.len(), 64);
    refused(rig.call("POST", PATH, &c.body(r#""do":"answer","button":"a""#)), 409, "not_listened");
    refused(rig.call("POST", PATH, &c.body(r#""do":"begin","task":"abx","rounds":16"#)), 409, "test_runs");
    // The check: a listener who hears it. It says at once whether an answer was right.
    let answer = |hears: bool| {
        let v = act(&rig, &c, r#""do":"listen","button":"x""#);
        assert_eq!(get(&v, "session.may_answer"), &Value::Bool(true));
        let sound = rig.engine().sound.unwrap();
        act(&rig, &c, if (sound != 0) == hears { r#""do":"answer","button":"b""# } else { r#""do":"answer","button":"a""# })
    };
    for i in 0..5 {
        let v = answer(true);
        assert_eq!((get(&v, "session.last_right"), num(&v, "session.step")), (&Value::Bool(true), (i / 4) as f64));
    }
    let v = act(&rig, &c, r#""do":"skip_check""#);
    assert_eq!((text(&v, "stage"), get(&v, "session.step"), num(&v, "session.round")), ("rounds", &Value::Null, 1.0));
    // The rounds: a listener who hears everything. Nothing tells how it goes.
    let answer = || {
        let v = act(&rig, &c, r#""do":"listen","button":"x""#);
        assert_eq!((get(&v, "result"), get(&v, "session.last_right")), (&Value::Null, &Value::Null));
        let b = rig.engine().sound.unwrap() != 0;
        act(&rig, &c, if b { r#""do":"answer","button":"b""# } else { r#""do":"answer","button":"a""# })
    };
    let mut last = Value::Null;
    for _ in 0..16 {
        last = answer();
        if text(&last, "stage") == "over" {
            break;
        }
        assert_eq!(get(&last, "result"), &Value::Null);
    }
    assert_eq!((text(&last, "stage"), text(&last, "result.verdict"), text(&last, "session.seal")), ("over", "heard", seal.as_str()));
    assert_eq!((num(&last, "result.right"), num(&last, "result.check_step"), get(&last, "result.says_nothing")), (num(&last, "result.rounds"), 0.0, &Value::Bool(false)));
    assert!(num(&last, "result.luck") < 0.05);
    // The key is the text whose checksum was shown first.
    assert_eq!(engine_blind::sha256_hex(text(&last, "result.key").as_bytes()), seal);
    assert_eq!(text(&rig.get("/v1/status"), "state"), "paused");
    refused(rig.call("POST", PATH, &c.body(r#""do":"listen","button":"x""#)), 409, "test_over");
    // Another one with the same versions, given up; then all is let go of.
    act(&rig, &c, r#""do":"begin","task":"preference","rounds":25"#);
    let v = act(&rig, &c, r#""do":"give_up""#);
    assert_eq!((text(&v, "result.verdict"), get(&v, "result.says_nothing")), ("unfinished", &Value::Bool(true)));
    let v = act(&rig, &c, r#""do":"close""#);
    assert_eq!((text(&v, "stage"), get(&v, "report")), ("none", &Value::Null));
}

/// The page was closed in the middle of a test: ten minutes after the last press the music stops, the memory is free, and the test is given up. The same
/// for versions that nobody ever began a test with.
#[test]
fn nobody_there_any_more() {
    use engine_control::{engine::*, request::*, trial::*};
    use engine_blind::{Button, SystemCoins, Task};
    use std::time::Duration;
    let refusal = |e: EngineError| Refusal::invalid(format!("{e:?}"));
    let (mut coins, began) = (SystemCoins::open().unwrap(), Instant::now());
    let at = |s: u64| began + Duration::from_secs(s);
    for begins in [true, false] {
        let mut e = fake();
        let level = outputs()[0].limits.start();
        activate(&mut e, SPEAKERS, level).unwrap();
        let item = Item { item_id: Id::new("a").unwrap(), url: url("a"), trim_db: 0.0, mime: None, size_bytes: None, duration_s: None, title: None, artist: None, album: None };
        e.set_queue(&[item], Some(Start { item_id: Id::new("a").unwrap(), position_s: 0.0, play: true })).unwrap();
        let ask = Compare { choose: vec![], leave_out: vec![], limiter: None, volume_db: -1.0, passage: None, length_s: 6.0, check: None, loud_spl: 95.0 };
        e.listening_prepare(ask.clone()).unwrap();
        let mut trial = Trial::new(ask, began);
        // The preparation may take as long as it likes.
        trial.look(&mut e, true, at(3000));
        e.advance(1.0);
        let mut last = 3000;
        if begins {
            trial.act(&mut e, Act::Begin(Task::Abx, 16), &mut coins, at(3500), refusal).unwrap();
            trial.act(&mut e, Act::Listen(Button::X), &mut coins, at(4000), refusal).unwrap();
            last = 4000;
        }
        trial.look(&mut e, true, at(last + 599));
        assert_ne!(e.listening().stage, ListeningStage::None);
        trial.look(&mut e, true, at(last + 600));
        assert_eq!((e.listening().stage, e.status().state == State::Paused), (ListeningStage::None, begins));
        let says = Trial::json(Some(&trial), &e);
        assert!(says.contains("\"left_alone\":true") && says.contains("\"verdict\":\"unfinished\"") == begins, "{says}");
        let why = trial.act(&mut e, Act::Begin(Task::Abx, 16), &mut coins, at(9000), refusal).unwrap_err();
        assert!(why.detail.contains("make them again"), "{why:?}");
    }
}

/// Pressing X is not hearing it: while the engine has not played it, and when it refuses to, there is nothing to answer.
#[test]
fn a_press_that_was_not_heard_does_not_count() {
    let rig = Rig::new();
    let c = Client::new(rig.session("page"));
    ready(&rig, &c);
    act(&rig, &c, r#""do":"begin","task":"abx","rounds":16"#);
    let may = |v: &Value| (get(v, "session.heard").clone(), get(v, "session.may_answer").clone());
    rig.engine().sound_waits = true;
    let v = act(&rig, &c, r#""do":"listen","button":"x""#);
    assert_eq!(may(&v), (Value::Bool(false), Value::Bool(false)));
    refused(rig.call("POST", PATH, &c.body(r#""do":"answer","button":"a""#)), 409, "not_listened");
    rig.engine().sound_waits = false;
    assert_eq!(may(&rig.get(PATH)), (Value::Bool(true), Value::Bool(true)));
    // The answer opens the next round, and in that one something else is played: the versions are made again first, which is no hearing either.
    act(&rig, &c, r#""do":"answer","button":"a""#);
    ok(rig.call("PUT", "/v1/queue", &c.queue(1, "abc", r#","start":{"item_id":"b","play":true}"#)));
    let v = act(&rig, &c, r#""do":"listen","button":"x""#);
    assert_eq!((text(&v, "stage"), text(&v, "progress.doing"), get(&v, "playing")), ("check", "making version A", &Value::Bool(false)));
    refused(rig.call("POST", PATH, &c.body(r#""do":"answer","button":"a""#)), 409, "not_listened");
    // Once they are there it plays by itself, and no answer in between says that a press is missing.
    rig.engine().advance(1.0);
    let v = loop {
        let v = rig.get(PATH);
        if get(&v, "playing") == &Value::Bool(true) {
            break v;
        }
        assert_ne!(get(&v, "progress"), &Value::Null);
    };
    assert_eq!((may(&v), text(&v, "session.button")), ((Value::Bool(true), Value::Bool(true)), "x"));
}

/// What was asked for behind a press that still waits for its versions is the listener's last word: then nothing begins by itself.
#[test]
fn a_press_that_waits_gives_way_to_a_newer_command() {
    for newer in ["pause", "play", "stop", "queue", "give_up", "none"] {
        let rig = Rig::new();
        let c = Client::new(rig.session("page"));
        ready(&rig, &c);
        act(&rig, &c, r#""do":"begin","task":"abx","rounds":16"#);
        ok(rig.call("PUT", "/v1/queue", &c.queue(1, "abc", r#","start":{"item_id":"b","play":true}"#)));
        act(&rig, &c, r#""do":"listen","button":"b""#);
        // The button that was pressed last, and not the one before.
        act(&rig, &c, r#""do":"listen","button":"a""#);
        match newer {
            "pause" | "play" => drop(ok(rig.call("POST", "/v1/transport", &c.body(&format!(r#""action":"{newer}""#))))),
            "stop" => drop(ok(rig.call("POST", "/v1/stop", "{}"))),
            "queue" => drop(ok(rig.call("PUT", "/v1/queue", &c.queue(2, "abc", r#","start":{"item_id":"c","play":true}"#)))),
            "give_up" => drop(act(&rig, &c, r#""do":"give_up""#)),
            _ => {}
        }
        rig.engine().advance(1.0);
        // Longer than the host takes to look.
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(rig.engine().sound, (newer == "none").then_some(0), "{newer}");
    }
}

/// Two sessions are run in step, press for press, by two listeners who hear nothing. Whatever hides behind X, every answer of the host is the same, but
/// for the seal.
#[test]
fn nothing_that_is_sent_depends_on_what_is_hidden() {
    let run = |presses: usize| {
        let rig = Rig::new();
        let c = Client::new(rig.session("page"));
        ready(&rig, &c);
        act(&rig, &c, r#""do":"begin","task":"abx","rounds":60"#);
        act(&rig, &c, r#""do":"skip_check""#);
        let (mut said, mut sounds) = (Vec::new(), Vec::new());
        for i in 0..presses {
            let what = [r#""do":"listen","button":"x""#, r#""do":"listen","button":"b""#, r#""do":"listen","button":"y""#, r#""do":"answer","button":"a""#][i % 4];
            let answer = ok(rig.call("POST", PATH, &c.body(what)));
            sounds.push(rig.engine().sound.unwrap());
            said.extend([answer, rig.get(PATH), rig.get("/v1/status")].map(blank));
        }
        (said, sounds)
    };
    // Three rounds: no test can be over by then.
    let runs: Vec<_> = (0..12).map(|_| run(12)).collect();
    assert!(runs.iter().any(|r| r.1 != runs[0].1), "the orders must differ, or this shows nothing");
    for r in &runs[1..] {
        for (a, b) in r.0.iter().zip(&runs[0].0) {
            assert_eq!(a, b);
        }
    }
}

/// How long the host takes to answer "play X" when X is the version that plays already, and when it is the other: a listener with a stopwatch is right as
/// often as a coin.
#[test]
fn a_stopwatch_does_not_help() {
    let rig = Rig::new();
    let c = Client::new(rig.session("page"));
    ready(&rig, &c);
    let (mut right, mut rounds) = (0.0, 0.0);
    while rounds < 400.0 {
        act(&rig, &c, r#""do":"begin","task":"abx","rounds":16"#);
        act(&rig, &c, r#""do":"skip_check""#);
        let time = |button: &str| {
            let body = c.body(&format!(r#""do":"listen","button":"{button}""#));
            let began = Instant::now();
            rig.call("POST", PATH, &body);
            began.elapsed().as_secs_f64()
        };
        loop {
            // From A to A, from A to B, and from A to X: which of the two is it like?
            let (mut same, mut other, mut x) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
            for _ in 0..3 {
                time("a");
                same = same.min(time("a"));
                other = other.min(time("b"));
                time("a");
                x = x.min(time("x"));
            }
            let v = act(&rig, &c, if (x - same).abs() < (x - other).abs() { r#""do":"answer","button":"a""# } else { r#""do":"answer","button":"b""# });
            if text(&v, "stage") == "over" {
                (right, rounds) = (right + num(&v, "result.right"), rounds + num(&v, "result.rounds"));
                break;
            }
        }
    }
    let sigmas = (right - rounds / 2.0) / (rounds / 4.0).sqrt();
    println!("by the clock {right} of {rounds} right, {sigmas:+.1} sigma from a coin");
    assert!(sigmas.abs() < 4.0);
}

#[test]
fn what_makes_no_sense_is_refused() {
    let rig = Rig::new();
    let c = Client::new(rig.session("page"));
    refused(rig.call("PUT", PATH, &c.body(B)), 409, "out_of_reach");
    ready(&rig, &c);
    for body in [r#""b":{"volume_db":1}"#, r#""b":{"volume_db":-21}"#, r#""b":{"leave_out":[1]}"#, r#""b":{},"passage":{"from_s":1}"#, r#""b":{},"length_s":1"#, r#""b":{},"check":"loudness"#, r#""b":{},"loud_db_spl":140"#] {
        assert!(matches!(rig.call("PUT", PATH, &c.body(body)).0, 400 | 422), "{body}");
    }
    refused(rig.call("PUT", PATH, &c.body(r#""b":{"nothing":1}"#)), 422, "unknown_field");
    refused(rig.call("PUT", PATH, &c.body(r#""b":{"leave_out":["limiter"]}"#)), 409, "option_refused");
    ready_again(&rig, &c);
    for body in [r#""do":"begin""#, r#""do":"begin","task":"abx","rounds":17"#, r#""do":"listen""#, r#""do":"listen","button":"q""#, r#""do":"dance""#, r#""do":"close","button":"a""#] {
        let (status, text) = rig.call("POST", PATH, &c.body(body));
        assert_eq!(status, 422, "{body}: {text:?}");
    }
    // Only for whoever is in control, and a repeated answer counts once.
    let other = Client::new("s-0123456789abcdef0123".into());
    refused(rig.call("POST", PATH, &other.body(r#""do":"close""#)), 409, "superseded");
    act(&rig, &c, r#""do":"begin","task":"preference","rounds":16"#);
    act(&rig, &c, r#""do":"skip_check""#);
    refused(rig.call("POST", PATH, &c.body(r#""do":"listen","button":"a""#)), 422, "invalid");
    act(&rig, &c, r#""do":"listen","button":"two""#);
    let once = c.body(r#""do":"answer","button":"two""#);
    assert_eq!(num(&ok(rig.call("POST", PATH, &once)), "session.round"), 2.0);
    assert_eq!(num(&ok(rig.call("POST", PATH, &once)), "session.round"), 2.0);
}

fn ready_again(rig: &Rig, c: &Client) {
    ok(rig.call("PUT", PATH, &c.body(B)));
    rig.engine().advance(1.0);
}
