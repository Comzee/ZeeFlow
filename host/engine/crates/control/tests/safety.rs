// SPDX-License-Identifier: MIT
//! Nothing gets louder than somebody asked for: levels, guards, the switch of the output, and a long random run of all of it.
mod common;
use common::*;
use engine_control::engine::*;
use engine_control::fake::{Fault, FakeEngine};
use engine_control::json::Value;

fn volume(rig: &Rig, body: &str) -> (u16, Value) {
    rig.call("PUT", "/v1/outputs/speakers/volume", body)
}

#[test]
fn louder_has_rules_and_quieter_has_none() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    // quieter: no session, no from_db
    assert_eq!(num(&ok(volume(&rig, r#"{"level_db":-20}"#)), "outputs.0.level_db"), -20.0);
    // louder: session, command and the level that was seen
    refused(volume(&rig, r#"{"level_db":-18,"from_db":-20}"#), 422, "invalid");
    refused(volume(&rig, &format!(r#"{{"session_id":"{}","level_db":-18,"from_db":-20}}"#, c.session)), 422, "invalid");
    refused(volume(&rig, &c.body(r#""level_db":-18"#)), 422, "invalid");
    refused(volume(&rig, r#"{"session_id":"0123456789abcdef","command_id":"command-1","level_db":-18,"from_db":-20}"#), 409, "superseded");
    // a stale slider
    refused(volume(&rig, &c.body(r#""level_db":-14,"from_db":-16"#)), 409, "level_moved");
    ok(volume(&rig, &c.body(r#""level_db":-14.5,"from_db":-20.5"#)));
    // a big jump
    refused(volume(&rig, &c.body(r#""level_db":-8,"from_db":-14.5"#)), 409, "step_too_large");
    let s = ok(volume(&rig, &c.body(r#""level_db":-8,"from_db":-14.5,"allow_large_step":true"#)));
    assert_eq!(num(&s, "outputs.0.level_db"), -8.0);
    // outside the range: refused, never moved into it
    refused(volume(&rig, r#"{"level_db":-60.5}"#), 422, "invalid");
    refused(volume(&rig, r#"{"level_db":0.5}"#), 422, "invalid");
    let over = c.body(r#""level_db":-9.9,"from_db":-30,"allow_large_step":true"#);
    refused(rig.call("PUT", "/v1/outputs/headphones/volume", &over), 409, "above_ceiling");
    assert_eq!(num(&rig.get("/v1/status"), "outputs.1.level_db"), -30.0);
    refused(rig.call("PUT", "/v1/outputs/cellar/volume", r#"{"level_db":-60}"#), 404, "no_such_output");
}

#[test]
fn a_late_repeat_does_not_undo_what_came_after_it() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    let up = c.body(r#""level_db":-14,"from_db":-16"#);
    ok(volume(&rig, &up));
    ok(volume(&rig, &c.body(r#""level_db":-16"#)));
    assert_eq!(num(&ok(volume(&rig, &up)), "outputs.0.level_db"), -16.0, "the raise is not done twice");
    // and a repeated step down is not done twice either
    let down = c.body(r#""level_db":-30"#);
    ok(volume(&rig, &down));
    ok(volume(&rig, &c.body(r#""level_db":-25,"from_db":-30"#)));
    assert_eq!(num(&ok(volume(&rig, &down)), "outputs.0.level_db"), -25.0);
}

#[test]
fn a_level_of_an_output_not_in_use_waits_for_it() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    ok(rig.call("PUT", "/v1/outputs/headphones/volume", &c.body(r#""level_db":-26,"from_db":-30"#)));
    assert_eq!(rig.engine().gain().applied_db, -16.0, "the speakers are untouched");
    ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"headphones""#)));
    assert_eq!(rig.engine().gain(), Gain { applied_db: -26.0, target_db: -26.0 });
}

#[test]
fn guards() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    let guard = |ceiling: f64, generation: u64| rig.call("PUT", "/v1/outputs/speakers/guard", &c.body(&format!(r#""ceiling_db":{ceiling},"generation":{generation}"#)));
    let end = |generation: u64| rig.call("DELETE", &format!("/v1/outputs/speakers/guard?generation={generation}"), "");
    refused(guard(-30.0, 5), 409, "above_ceiling"); // the level first
    ok(volume(&rig, r#"{"level_db":-40}"#));
    let s = ok(guard(-30.0, 5));
    assert_eq!((num(&s, "outputs.0.ceiling_db"), num(&s, "outputs.0.guard.generation")), (-30.0, 5.0));
    refused(volume(&rig, &c.body(r#""level_db":-29.9,"from_db":-40,"allow_large_step":true"#)), 409, "above_ceiling");
    ok(volume(&rig, &c.body(r#""level_db":-36,"from_db":-40"#)));
    // the same generation: only lower
    refused(guard(-29.0, 5), 409, "old_generation");
    ok(guard(-32.0, 5));
    refused(guard(-50.0, 4), 409, "old_generation");
    // stop, another session and another output do not end it
    ok(rig.call("POST", "/v1/stop", ""));
    let c2 = Client::new(rig.session("y"));
    ok(rig.call("PUT", "/v1/active-output", &c2.body(r#""output_id":"headphones""#)));
    ok(rig.call("PUT", "/v1/active-output", &c2.body(r#""output_id":"speakers""#)));
    refused(volume(&rig, &c2.body(r#""level_db":-31,"from_db":-36"#)), 409, "above_ceiling");
    // its end: the exact number, once; a repeat is fine; the number is used up
    refused(end(4), 409, "old_generation");
    refused(end(6), 409, "old_generation");
    assert_eq!(get(&ok(end(5)), "outputs.0.guard"), &Value::Null);
    ok(end(5));
    refused(rig.call("PUT", "/v1/outputs/speakers/guard", &c2.body(r#""ceiling_db":-32,"generation":5"#)), 409, "old_generation");
    ok(rig.call("PUT", "/v1/outputs/speakers/guard", &c2.body(r#""ceiling_db":-32,"generation":6"#)));
    refused(end(5), 409, "old_generation");
    for bad in ["", "?generation=0", "?generation=x", "?generation=-1", "?generation=9007199254740992"] {
        refused(rig.call("DELETE", &format!("/v1/outputs/speakers/guard{bad}"), ""), 422, "invalid");
    }
}

/// The samples still on their way out are as loud as they were made.
#[test]
fn a_guard_waits_for_the_ramp() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    rig.engine().ramps = true;
    ok(volume(&rig, r#"{"level_db":-40}"#));
    let body = c.body(r#""ceiling_db":-30,"generation":1"#);
    let p = refused(rig.call("PUT", "/v1/outputs/speakers/guard", &body), 409, "above_ceiling");
    assert_eq!(get(&p, "retryable"), &Value::Bool(true));
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"play","expect":{"max_level_db":-30}"#)), 409, "expectation_failed");
    rig.engine().advance(0.1);
    // Up and down again at once: neither the level that leaves now nor the one asked for last shows the louder moment between them.
    ok(volume(&rig, &c.body(r#""level_db":-16,"from_db":-40,"allow_large_step":true"#)));
    ok(volume(&rig, r#"{"level_db":-40}"#));
    assert_eq!(rig.engine().gain(), Gain { applied_db: -40.0, target_db: -40.0 });
    let body = c.body(r#""ceiling_db":-30,"generation":1"#);
    let p = refused(rig.call("PUT", "/v1/outputs/speakers/guard", &body), 409, "above_ceiling");
    assert_eq!(get(&p, "retryable"), &Value::Bool(true));
    rig.engine().advance(0.1);
    ok(rig.call("PUT", "/v1/outputs/speakers/guard", &body));
}

/// Bass and treble that follow the volume are louder than the level says: the engine hears of every ceiling, and a guard waits for them too.
#[test]
fn a_guard_waits_for_bass_and_treble() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    let told = || rig.engine().ceiling_db[0];
    let most = told();
    ok(volume(&rig, r#"{"level_db":-40}"#));
    rig.engine().boosted = true;
    let body = c.body(r#""ceiling_db":-30,"generation":1"#);
    let p = refused(rig.call("PUT", "/v1/outputs/speakers/guard", &body), 409, "above_ceiling");
    assert_eq!((get(&p, "retryable"), told()), (&Value::Bool(true), -30.0));
    rig.engine().advance(0.1);
    ok(rig.call("PUT", "/v1/outputs/speakers/guard", &body));
    ok(volume(&rig, r#"{"level_db":-41}"#));
    assert_eq!(told(), -30.0);
    ok(rig.call("DELETE", "/v1/outputs/speakers/guard?generation=1", ""));
    assert_eq!(told(), most);
    // One that was refused and never asked for again holds nothing back for long.
    rig.engine().boosted = true;
    refused(rig.call("PUT", "/v1/outputs/speakers/guard", &c.body(r#""ceiling_db":-30,"generation":2"#)), 409, "above_ceiling");
    ok(volume(&rig, r#"{"level_db":-42}"#));
    assert_eq!(told(), most);
}

#[test]
fn an_engine_that_does_not_take_a_level_is_noticed() {
    let rig = Rig::new();
    rig.engine().fault = Some(Fault::VolumeIgnored);
    refused(volume(&rig, r#"{"level_db":-40}"#), 503, "output_unavailable");
    assert_eq!(num(&rig.get("/v1/status"), "outputs.0.level_db"), -16.0, "the status says what is true");
}

/// Every way an activation can fail ends in silence, or says that silence is not certain.
#[test]
fn activation_fails_closed() {
    let level = |o: Output| outputs()[o.index()].limits.start();
    for (fault, want) in [
        (Fault::MuteKeepsOutput, ActivateError::MuteFailed),
        (Fault::MuteKeepsGeneration, ActivateError::MuteFailed),
        (Fault::ProfileKeepsGain, ActivateError::GainNotAtLevel),
        (Fault::ProfileRamps, ActivateError::GainNotAtLevel),
        (Fault::ProfileEnables, ActivateError::GainNotAtLevel),
        (Fault::EnableFails, ActivateError::EndpointFailed),
        (Fault::EnableRaises, ActivateError::EndpointFailed),
    ] {
        let mut e: FakeEngine = fake();
        activate(&mut e, SPEAKERS, level(SPEAKERS)).unwrap();
        e.fault = Some(fault);
        assert_eq!(activate(&mut e, HEADPHONES, level(HEADPHONES)), Err(want), "{fault:?}");
        assert_eq!(e.output().is_none(), want != ActivateError::MuteFailed || fault == Fault::MuteKeepsGeneration, "{fault:?}");
        e.fault = None;
        activate(&mut e, HEADPHONES, level(HEADPHONES)).unwrap();
        assert_eq!((e.output(), e.gain().applied_db), (Some(HEADPHONES), -30.0));
    }
}

/// Two clients, late and repeated requests, everything at random. After each step: no output is above its ceiling, and no level went
/// up except by a raise that was accepted, from the level its sender saw.
#[test]
fn a_long_random_run_never_gets_louder_by_itself() {
    let rig = Rig::new();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut clients = [Client::new(rig.session("one")), Client::new(rig.session("two"))];
    let mut sent: Vec<(&str, String, String)> = Vec::new();
    let mut levels = [-16.0, -30.0];
    let names = ["speakers", "headphones"];
    let mut accepted = 0;
    for step in 0..4000 {
        let c = &clients[rnd(2) as usize];
        let o = rnd(2) as usize;
        let db = |x: u64| -(x as f64) / 2.0;
        let (method, path, body) = match rnd(9) {
            0..=2 => {
                let large = if rnd(4) == 0 { r#","allow_large_step":true"# } else { "" };
                let from = if rnd(3) == 0 { db(rnd(121)) } else { levels[o] };
                ("PUT", format!("/v1/outputs/{}/volume", names[o]), c.body(&format!(r#""level_db":{},"from_db":{from}{large}"#, db(rnd(121)))))
            }
            3 => ("PUT", format!("/v1/outputs/{}/guard", names[o]), c.body(&format!(r#""ceiling_db":{},"generation":{}"#, db(rnd(121)), rnd(40) + 1))),
            4 => ("DELETE", format!("/v1/outputs/{}/guard?generation={}", names[o], rnd(40) + 1), String::new()),
            5 => ("PUT", "/v1/active-output".into(), c.body(&format!(r#""output_id":"{}""#, names[o]))),
            6 => ("PUT", "/v1/queue".into(), c.queue(num(&rig.get("/v1/status"), "queue.revision") as u64, "abc", r#","start":{"item_id":"a","play":true}"#)),
            7 if rnd(4) == 0 => {
                let i = rnd(2) as usize;
                clients[i] = Client::new(rig.session("again"));
                continue;
            }
            _ if !sent.is_empty() => sent[rnd(sent.len() as u64) as usize].clone(), // an old request arrives (again)
            _ => continue,
        };
        rig.engine().ramps = rnd(2) == 0;
        let (status, answer) = rig.call(method, &path, &body);
        rig.engine().advance(rnd(3) as f64);
        let s = rig.get("/v1/status");
        for i in 0..2 {
            let (level, ceiling) = (num(&s, &format!("outputs.{i}.level_db")), num(&s, &format!("outputs.{i}.ceiling_db")));
            assert!(level <= ceiling, "step {step}: {level} above {ceiling}");
            if level > levels[i] {
                accepted += 1;
let why = format!("step {step}: {} went from {} to {level} by {method} {path} {body}: {answer:?}", names[i], levels[i]);
                assert!(status == 200 && path == format!("/v1/outputs/{}/volume", names[i]), "{why}");
                let asked = engine_control::json::parse(body.as_bytes()).unwrap();
                assert!(num(&asked, "level_db") == level && (num(&asked, "from_db") - levels[i]).abs() <= 0.5, "{why}");
            }
            levels[i] = level;
        }
        let e = rig.engine();
        let active = if text(&s, "active_output_id") == "speakers" { 0 } else { 1 };
        assert_eq!(e.gain().target_db as f64, levels[active], "step {step}: the engine and the status differ");
        assert!(e.peak_db[1] <= -10.0, "step {step}: the headphones played at {}", e.peak_db[1]);
        drop(e);
        if sent.len() < 200 { sent.push((method, path, body)) } else { let i = rnd(200) as usize; sent[i] = (method, path, body) }
    }
    assert!(accepted > 50, "the run must raise levels to mean anything: {accepted}");
}
