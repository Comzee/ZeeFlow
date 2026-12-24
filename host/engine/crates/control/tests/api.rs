// SPDX-License-Identifier: MIT
//! The interface as `player/control-api.md` describes it, over HTTP and the fake engine.
mod common;
use common::*;
use engine_control::engine::PlayErrorCode;
use engine_control::json::Value;

const START_A: &str = r#","start":{"item_id":"a","play":true}"#;

fn playing() -> (Rig, Client) {
    let rig = Rig::new();
    let c = Client::new(rig.session("living room"));
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "abc", START_A)));
    (rig, c)
}

#[test]
fn info_and_the_first_status() {
    let rig = Rig::new();
    let i = rig.get("/v1/info");
    assert_eq!((text(&i, "name"), text(&i, "api_version"), num(&i, "max_queue_items")), ("test host", "1.0", 256.0));
    assert_eq!((text(&i, "outputs.1.output_id"), num(&i, "outputs.1.max_db"), num(&i, "outputs.1.start_db"), num(&i, "outputs.1.max_rate_hz")), ("headphones", -10.0, -30.0, 192_000.0));
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "active_output_id"), text(&s, "current_item_id"), text(&s, "session.session_id")), ("stopped", "speakers", "null", "null"));
    assert_eq!((num(&s, "outputs.0.level_db"), num(&s, "outputs.1.ceiling_db"), num(&s, "play_serial"), num(&s, "queue.revision")), (-16.0, -10.0, 0.0, 0.0));
    assert_eq!(text(&s, "boot_id"), text(&i, "boot_id"));
    // nothing changed: the same number
    assert_eq!(num(&rig.get("/v1/status"), "seq"), num(&s, "seq"));
}

#[test]
fn an_album_from_start_to_end() {
    let (rig, c) = playing();
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "current_item_id"), num(&s, "play_serial"), num(&s, "queue.revision")), ("playing", "a", 1.0, 1.0));
    assert_eq!((text(&s, "queue.items.1.load"), text(&s, "queue.items.2.load"), num(&s, "duration_s"), num(&s, "source.rate_hz")), ("ready", "none", 100.0, 44_100.0));
    rig.engine().advance(30.5);
    assert_eq!(num(&rig.get("/v1/status"), "position_s"), 30.5);
    ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"pause""#)));
    ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"pause","item_id":"a""#)));
    assert_eq!(text(&rig.get("/v1/status"), "state"), "paused", "a second pause is not a toggle");
    ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"seek","item_id":"a","position_s":99"#)));
    let s = ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play""#)));
    assert_eq!((text(&s, "state"), num(&s, "position_s"), num(&s, "play_serial")), ("playing", 99.0, 1.0));
    // into the next one: serial and row change together
    rig.engine().advance(2.0);
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "current_item_id"), num(&s, "play_serial"), num(&s, "position_s")), ("playing", "b", 2.0, 1.0));
    rig.engine().starve(true);
    assert_eq!(text(&rig.get("/v1/status"), "state"), "waiting");
    rig.engine().starve(false);
    // the end of the list: stopped, the last row stays, no error
    rig.engine().advance(500.0);
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "current_item_id"), get(&s, "last_error")), ("stopped", "c", &Value::Null));
    // skip = play with the row that is wanted
    let s = ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play","item_id":"b","position_s":10"#)));
    assert_eq!((text(&s, "current_item_id"), num(&s, "position_s"), num(&s, "play_serial")), ("b", 10.0, 4.0));
    ok(rig.call("POST", "/v1/stop", ""));
    assert_eq!(text(&rig.get("/v1/status"), "state"), "stopped");
}

#[test]
fn a_failed_load_never_looks_like_the_end() {
    let rig = Rig::new();
    let c = Client::new(rig.session("x"));
    rig.engine().track(&url("z"), engine_control::fake::Track::Fails(PlayErrorCode::BadAudio));
    let s = ok(rig.call("PUT", "/v1/queue", &c.queue(0, "za", r#","start":{"item_id":"z","play":true}"#)));
    assert_eq!((text(&s, "state"), text(&s, "last_error.code"), text(&s, "last_error.item_id")), ("stopped", "bad_audio", "z"));
    assert_eq!(num(&s, "last_error.play_serial"), num(&s, "play_serial"));
    let s = ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play","item_id":"a""#)));
    assert_eq!(get(&s, "last_error"), &Value::Null, "cleared by the next play");
}

#[test]
fn a_start_with_play_false_ends_paused() {
    let rig = Rig::new();
    rig.engine().slow_loads = true;
    let c = Client::new(rig.session("x"));
    let s = ok(rig.call("PUT", "/v1/queue", &c.queue(0, "a", r#","start":{"item_id":"a","play":false,"position_s":7}"#)));
    assert_eq!((text(&s, "state"), num(&s, "play_serial"), text(&s, "queue.items.0.load")), ("loading", 1.0, "loading"));
    assert_eq!(num(&s, "position_s"), 7.0, "where it will start");
    rig.engine().finish_load();
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), num(&s, "position_s")), ("paused", 7.0));
}

#[test]
fn changing_the_list_under_the_music() {
    let (rig, c) = playing();
    // preload another next row: the music goes on, nothing starts again
    let s = ok(rig.call("PUT", "/v1/queue", &c.queue(1, "ade", "")));
    assert_eq!((text(&s, "state"), num(&s, "play_serial"), num(&s, "queue.revision"), text(&s, "queue.items.1.item_id")), ("playing", 1.0, 2.0, "d"));
    refused(rig.call("PUT", "/v1/queue", &c.queue(1, "ab", "")), 409, "stale_queue");
    refused(rig.call("PUT", "/v1/queue", &c.queue(2, "bc", "")), 409, "current_missing");
    refused(rig.call("PUT", "/v1/queue", &c.queue(2, "ab", r#","start":{"item_id":"c","play":true}"#)), 404, "no_such_item");
    refused(rig.call("PUT", "/v1/queue", &c.queue(2, "aa", "")), 422, "invalid");
    rig.engine().next_committed = true;
    refused(rig.call("PUT", "/v1/queue", &c.queue(2, "abe", "")), 409, "too_late");
    // what comes after the committed row may still change
    ok(rig.call("PUT", "/v1/queue", &c.queue(2, "adc", "")));
    // the same id for something else
    let other = c.body(&format!(r#""queue_revision":3,"items":[{{"item_id":"a","url":"{}"}}]"#, url("b")));
    refused(rig.call("PUT", "/v1/queue", &other), 422, "invalid");
    let evil = c.body(r#""queue_revision":3,"items":[{"item_id":"a","url":"http://192.168.1.20:8878/t/a.flac"},{"item_id":"q","url":"http://x@evil/"}]"#);
    refused(rig.call("PUT", "/v1/queue", &evil), 422, "url_not_allowed");
    let many: String = (0..257).map(|i| format!(r#"{{"item_id":"i{i}","url":"{}"}},"#, url("a"))).collect();
    refused(rig.call("PUT", "/v1/queue", &c.body(&format!(r#""queue_revision":3,"items":[{}]"#, many.trim_end_matches(',')))), 422, "too_many_items");
    assert_eq!(num(&rig.get("/v1/status"), "queue.revision"), 3.0, "a refusal changes nothing");
    // stopped, any list is taken, an empty one too
    ok(rig.call("POST", "/v1/stop", ""));
    let s = ok(rig.call("PUT", "/v1/queue", &c.queue(3, "", "")));
    assert_eq!(text(&s, "current_item_id"), "null");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"play""#)), 404, "no_such_item");
}

#[test]
fn seek_needs_its_row() {
    let (rig, c) = playing();
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"seek","item_id":"b","position_s":1"#)), 409, "expectation_failed");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"seek","item_id":"zz","position_s":1"#)), 404, "no_such_item");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"seek","item_id":"a","position_s":100.5"#)), 422, "invalid");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"seek","item_id":"a""#)), 422, "invalid");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"pause","item_id":"b""#)), 409, "expectation_failed");
}

#[test]
fn one_client_wins() {
    let rig = Rig::new();
    let first = Client::new(rig.session("kitchen"));
    let held = refused(rig.call("POST", "/v1/session", r#"{"client_name":"bath"}"#), 409, "session_held");
    assert!(text(&held, "detail").contains("kitchen"));
    ok(rig.call("PUT", "/v1/queue", &first.queue(0, "ab", START_A)));
    let second = Client::new(rig.session("bath"));
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "session.client_name")), ("playing", "bath"), "a takeover does not disturb the music");
    refused(rig.call("POST", "/v1/transport", &first.body(r#""action":"pause""#)), 409, "superseded");
    ok(rig.call("POST", "/v1/transport", &second.body(r#""action":"pause""#)));
    // the loser may still turn down and stop
    ok(rig.call("PUT", "/v1/outputs/speakers/volume", &format!(r#"{{"session_id":"{}","level_db":-20}}"#, first.session)));
    ok(rig.call("PUT", "/v1/outputs/speakers/volume", r#"{"level_db":-25}"#));
    ok(rig.call("POST", "/v1/stop", ""));
}

#[test]
fn a_repeated_command_is_carried_out_once() {
    let (rig, c) = playing();
    let skip = c.body(r#""action":"play","item_id":"b""#);
    assert_eq!(num(&ok(rig.call("POST", "/v1/transport", &skip)), "play_serial"), 2.0);
    rig.engine().advance(5.0);
    let s = ok(rig.call("POST", "/v1/transport", &skip));
    assert_eq!((num(&s, "play_serial"), num(&s, "position_s")), (2.0, 5.0), "the same outcome with the present status");
    refused(rig.call("POST", "/v1/transport", &skip.replace("\"b\"", "\"c\"")), 422, "command_id_reused");
    // a refusal is an outcome too
    let seek = c.body(r#""action":"seek","item_id":"c","position_s":1"#);
    refused(rig.call("POST", "/v1/transport", &seek), 409, "expectation_failed");
    ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play","item_id":"c""#)));
    refused(rig.call("POST", "/v1/transport", &seek), 409, "expectation_failed");
    // the 64 before it are still known
    let old = c.body(r#""action":"play","item_id":"a""#);
    ok(rig.call("POST", "/v1/transport", &old));
    for _ in 0..63 {
        ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"pause""#)));
    }
    let serial = num(&rig.get("/v1/status"), "play_serial");
    assert_eq!(num(&ok(rig.call("POST", "/v1/transport", &old)), "play_serial"), serial);
}

#[test]
fn conditions_are_checked_when_the_command_runs() {
    let (rig, c) = playing();
    for (expect, holds) in [
        (r#""output_id":"speakers","max_level_db":-16,"play_serial":1"#, true),
        (r#""output_id":"headphones""#, false),
        (r#""max_level_db":-16.5"#, false),
        (r#""play_serial":2"#, false),
        (r#""guard_generation":1"#, false),
    ] {
        let r = rig.call("POST", "/v1/transport", &c.body(&format!(r#""action":"play","expect":{{{expect}}}"#)));
        if holds { drop(ok(r)) } else { drop(refused(r, 409, "expectation_failed")) }
    }
    ok(rig.call("PUT", "/v1/outputs/speakers/guard", &c.body(r#""ceiling_db":-16,"generation":7"#)));
    ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play","expect":{"guard_generation":7}"#)));
}

#[test]
fn switching_the_output() {
    let (rig, c) = playing();
    ok(rig.call("PUT", "/v1/outputs/speakers/volume", &c.body(r#""level_db":-12,"from_db":-16"#)));
    let s = ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"headphones""#)));
    assert_eq!((text(&s, "state"), text(&s, "active_output_id"), text(&s, "current_item_id"), num(&s, "outputs.1.level_db")), ("stopped", "headphones", "a", -30.0));
    let s = ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play""#)));
    assert_eq!(text(&s, "state"), "playing");
    // chosen again: it is so already, the music goes on
    assert_eq!(text(&ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"headphones""#))), "state"), "playing");
    // back: the speakers have their own last level, not the headphones'
    ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"speakers""#)));
    assert_eq!(engine_control::engine::Engine::gain(&*rig.engine()).applied_db, -12.0);
    refused(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"cellar""#)), 404, "no_such_output");
}

#[test]
fn an_output_that_does_not_come_up_stays_silent_and_can_be_tried_again() {
    let (rig, c) = playing();
    rig.engine().fault = Some(engine_control::fake::Fault::EnableFails);
    let switch = c.body(r#""output_id":"headphones""#);
    let p = refused(rig.call("PUT", "/v1/active-output", &switch), 503, "output_unavailable");
    assert_eq!(get(&p, "retryable"), &Value::Bool(true));
    assert_eq!(text(&rig.get("/v1/status"), "state"), "stopped");
    refused(rig.call("POST", "/v1/transport", &c.body(r#""action":"play""#)), 503, "output_unavailable");
    rig.engine().fault = None;
    // the very same command: a refusal that may go away is not remembered
    assert_eq!(text(&ok(rig.call("PUT", "/v1/active-output", &switch)), "active_output_id"), "headphones");
}

#[test]
fn unknown_fields_and_bad_values_are_refused() {
    let (rig, c) = playing();
    for body in [
        c.body(r#""action":"play","quietly":true"#),
        c.body(r#""action":"play","expect":{"max_level":-30}"#),
    ] {
        refused(rig.call("POST", "/v1/transport", &body), 422, "unknown_field");
    }
    refused(rig.call("PUT", "/v1/queue", &c.queue(1, "a", r#","start":{"item_id":"a","play":true,"x":1}"#)), 422, "unknown_field");
    refused(rig.call("GET", "/v1/status?x=1", ""), 422, "unknown_field");
    for body in [
        c.body(r#""action":"toggle""#),
        c.body(r#""action":"play","position_s":5"#),
        c.body(r#""action":"play","item_id":null"#),
        c.body(r#""action":"play","item_id":"a b""#),
        c.body(r#""action":"play","expect":{"play_serial":1.5}"#),
        c.body(r#""action":"play","action":"pause""#),
        r#"{"action":"play"}"#.to_string(),
        "[]".to_string(),
        "{".to_string(),
    ] {
        refused(rig.call("POST", "/v1/transport", &body), 422, "invalid");
    }
}

#[test]
fn the_status_says_why_the_music_ended() {
    let rig = Rig::new();
    let why = || text(&rig.get("/v1/status"), "stopped_by").to_string();
    assert_eq!(why(), "null", "nothing has played yet");
    ok(rig.call("POST", "/v1/stop", ""));
    assert_eq!(why(), "null");
    let c = Client::new(rig.session("x"));
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "a", START_A)));
    assert_eq!(why(), "null");
    rig.engine().advance(200.0);
    assert_eq!(why(), "end");
    ok(rig.call("POST", "/v1/stop", ""));
    assert_eq!(why(), "end", "a stop after the end is not what ended it");
    let play = || ok(rig.call("POST", "/v1/transport", &c.body(r#""action":"play""#)));
    play();
    ok(rig.call("POST", "/v1/stop", ""));
    assert_eq!(why(), "command");
    play();
    ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"headphones""#)));
    assert_eq!(why(), "command");
    play();
    rig.engine().fail(PlayErrorCode::DspFailed);
    assert_eq!((why().as_str(), text(&rig.get("/v1/status"), "last_error.code")), ("error", "dsp_failed"));
}

#[test]
fn choosing_the_dsp() {
    let (rig, c) = playing();
    let path = "/v1/outputs/speakers/dsp";
    let has_dsp = |v: &Value| matches!(get(v, "features"), Value::Arr(f) if f.contains(&Value::Str("dsp".into())));
    assert!(has_dsp(&rig.get("/v1/info")));
    let o = rig.get(path);
    assert_eq!((text(&o, "kinds.0.kind"), text(&o, "kinds.0.chosen"), num(&o, "kinds.0.options.0.cpu_share")), ("filter_1x", "kaiser-long", 0.4));
    assert_eq!((text(&o, "kinds.0.options.2.refused"), get(&o, "kinds.1.options.0.cpu_share")), ("needs more than one processor core", &Value::Null));
    assert!(matches!(get(&o, "kinds"), Value::Arr(k) if k.len() == 5), "a kind without options is left out");
    assert_eq!((text(&o, "kinds.3.kind"), text(&o, "kinds.3.chosen"), text(&o, "kinds.4.kind")), ("rate", "own-family", "format"));
    assert_eq!(get(&o, "kept"), &Value::Bool(false));
    let from = |i: &str| text(&o, &format!("kinds.{i}.cpu_share_from")).to_string();
    assert_eq!((from("0.options.0"), from("0.options.1"), from("1.options.0")), ("author".into(), "host".into(), "null".into()));
    assert_eq!(text(&o, "kinds.0.options.0.group"), "Made up");
    assert_eq!((text(&o, "kinds.2.options.0.id"), num(&o, "kinds.2.options.0.rates_hz.0")), ("shaped", 176_400.0));
    // from the next track on
    let s = ok(rig.call("PUT", path, &c.body(r#""choose":{"filter_1x":"kaiser","shaper":"tpdf"}"#)));
    assert_eq!((text(&s, "outputs.0.dsp.chosen.filter_1x"), text(&s, "outputs.0.dsp.chosen.format"), get(&s, "outputs.0.dsp.pending")), ("kaiser", "pcm192", &Value::Bool(true)));
    rig.engine().advance(100.5);
    let s = rig.get("/v1/status");
    assert_eq!((num(&s, "play_serial"), get(&s, "outputs.0.dsp.pending")), (2.0, &Value::Bool(false)));
    // now: the place, the play and the level stay
    let s = ok(rig.call("PUT", path, &c.body(r#""choose":{"filter_1x":"kaiser-long"},"when":"now""#)));
    assert_eq!((num(&s, "play_serial"), num(&s, "position_s"), get(&s, "outputs.0.dsp.pending"), num(&s, "outputs.0.level_db")), (2.0, 0.5, &Value::Bool(false), -16.0));
    let s = ok(rig.call("PUT", path, &c.body(r#""choose":{"rate":"all-48k"},"when":"now""#)));
    assert_eq!(text(&s, "outputs.0.dsp.chosen.rate"), "all-48k");
    // refusals, all or nothing
    refused(rig.call("PUT", path, &c.body(r#""choose":{"shaper":"shaped","filter_1x":"kaiser-huge"}"#)), 409, "option_refused");
    refused(rig.call("PUT", path, &c.body(r#""choose":{"shaper":"shaped","format":"source"}"#)), 409, "option_refused");
    refused(rig.call("PUT", path, &c.body(r#""choose":{"shaper":"nothing-like-it"}"#)), 404, "no_such_option");
    refused(rig.call("PUT", path, &c.body(r#""choose":{"modulator":"dsm7"}"#)), 404, "no_such_option");
    refused(rig.call("PUT", path, &c.body(r#""choose":{"filter":"kaiser"}"#)), 422, "unknown_field");
    refused(rig.call("PUT", path, &c.body(r#""choose":{}"#)), 422, "invalid");
    refused(rig.call("PUT", path, &c.body(r#""choose":{"shaper":"tpdf"},"when":"later""#)), 422, "invalid");
    refused(rig.call("PUT", "/v1/outputs/headphones/dsp", &c.body(r#""choose":{"format":"pcm768"}"#)), 409, "option_refused");
    refused(rig.call("PUT", path, r#"{"session_id":"0123456789abcdef","command_id":"command-1","choose":{"shaper":"tpdf"}}"#), 409, "superseded");
    assert_eq!(text(&rig.get("/v1/status"), "outputs.0.dsp.chosen.shaper"), "tpdf");
    // the other output has its own
    assert_eq!(text(&rig.get("/v1/outputs/headphones/dsp"), "kinds.0.chosen"), "kaiser-long");
}

#[test]
fn a_choice_outlives_a_restart_and_a_newer_default_wins() {
    let dir = std::env::temp_dir().join(format!("zeeflow-control-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("choices.json");
    let start = || {
        let mut c = config();
        c.state_file = Some(file.clone());
        Rig::with(c)
    };
    let chosen = |rig: &Rig, kind: &str| text(&rig.get("/v1/status"), &format!("outputs.0.dsp.chosen.{kind}")).to_string();
    {
        let rig = start();
        let c = Client::new(rig.session("x"));
        assert_eq!(get(&rig.get("/v1/outputs/speakers/dsp"), "kept"), &Value::Bool(true));
        ok(rig.call("PUT", "/v1/outputs/speakers/dsp", &c.body(r#""choose":{"filter_1x":"kaiser","shaper":"tpdf"}"#)));
        ok(rig.call("PUT", "/v1/outputs/speakers/volume", &c.body(r#""level_db":-12,"from_db":-16"#)));
    }
    let saved = std::fs::read_to_string(&file).unwrap();
    {
        let rig = start();
        assert_eq!((chosen(&rig, "filter_1x"), chosen(&rig, "shaper")), ("kaiser".into(), "tpdf".into()));
        assert_eq!(num(&rig.get("/v1/status"), "outputs.0.level_db"), -16.0, "the level is not kept");
    }
    // the configuration had another default when the filter was chosen: the newer default wins, the shaper stays chosen
    std::fs::write(&file, saved.replacen("\"filter_1x\":\"kaiser-long\"", "\"filter_1x\":\"older\"", 1)).unwrap();
    {
        let rig = start();
        assert_eq!((chosen(&rig, "filter_1x"), chosen(&rig, "shaper")), ("kaiser-long".into(), "tpdf".into()));
    }
    // an option that is gone leaves the default and does not take the others with it
    std::fs::write(&file, saved.replacen("\"filter_1x\":\"kaiser\"", "\"filter_1x\":\"gone\"", 1)).unwrap();
    {
        let rig = start();
        assert_eq!((chosen(&rig, "filter_1x"), chosen(&rig, "shaper")), ("kaiser-long".into(), "tpdf".into()));
    }
    for damaged in ["", "{", "[]", r#"{"speakers":3}"#, r#"{"speakers":{"default":{"x":1},"chosen":null}}"#] {
        std::fs::write(&file, damaged).unwrap();
        assert_eq!(chosen(&start(), "filter_1x"), "kaiser-long", "{damaged}");
    }
    // nowhere to write: the choice works and says that it is not kept
    std::fs::remove_dir_all(&dir).unwrap();
    let rig = start();
    let c = Client::new(rig.session("x"));
    ok(rig.call("PUT", "/v1/outputs/speakers/dsp", &c.body(r#""choose":{"filter_1x":"kaiser"}"#)));
    assert_eq!(get(&rig.get("/v1/outputs/speakers/dsp"), "kept"), &Value::Bool(false));
}

#[test]
fn an_output_whose_target_plays_from_its_memory() {
    let rig = Rig::new();
    rig.engine().preload[0] = true;
    rig.engine().slow_loads = true;
    let c = Client::new(rig.session("x"));
    let info = rig.get("/v1/info");
    assert_eq!((get(&info, "outputs.0.preload"), get(&info, "outputs.1.preload")), (&Value::Bool(true), &Value::Bool(false)));
    let volume = |db: &str| rig.call("PUT", "/v1/outputs/speakers/volume", &format!(r#"{{"level_db":{db}}}"#));
    let transport = |rest: &str| rig.call("POST", "/v1/transport", &c.body(rest));
    let left = || get(&rig.get("/v1/status"), "outputs.0.plays_on_s").clone();
    let stop = || ok(rig.call("POST", "/v1/stop", ""));

    // play: false stays loading; a stop while loading silences for good.
    ok(rig.call("PUT", "/v1/queue", &c.queue(0, "ab", r#","start":{"item_id":"a","play":false}"#)));
    rig.engine().finish_load();
    assert_eq!((text(&rig.get("/v1/status"), "state"), left()), ("loading", Value::Null));
    stop();
    assert_eq!(left(), Value::Null);

    // While it plays nothing reaches it, and no client is told to try again by itself.
    ok(transport(r#""action":"play","item_id":"a""#));
    ok(transport(r#""action":"seek","item_id":"a","position_s":10"#));
    rig.engine().finish_load();
    assert_eq!(left(), Value::Num(90.0));
    for r in [
        transport(r#""action":"pause""#),
        transport(r#""action":"seek","item_id":"a","position_s":1"#),
        volume("-30"),
        rig.call("PUT", "/v1/outputs/speakers/dsp", &c.body(r#""choose":{"filter_1x":"kaiser"},"when":"now""#)),
    ] {
        let p = refused(r, 409, "out_of_reach");
        assert_eq!(get(&p, "retryable"), &Value::Bool(false));
        assert!(text(&p, "detail").contains("memory"));
    }
    assert_eq!(num(&rig.get("/v1/status"), "outputs.0.level_db"), -16.0);

    // A stop is a stop, and the status says that the sound goes on.
    let s = stop();
    assert_eq!((text(&s, "state"), text(&s, "stopped_by"), get(&s, "last_error"), num(&s, "outputs.0.plays_on_s")), ("stopped", "command", &Value::Null, 90.0));
    // The level is lower now, the sound is not: a guard would promise too much.
    ok(volume("-30"));
    let guard = |generation: u32| rig.call("PUT", "/v1/outputs/speakers/guard", &c.body(&format!(r#""ceiling_db":-20,"generation":{generation}"#)));
    assert_eq!(get(&refused(guard(1), 409, "above_ceiling"), "retryable"), &Value::Bool(true));
    ok(transport(r#""action":"play","item_id":"b""#));
    rig.engine().finish_load();
    let s = rig.get("/v1/status");
    assert_eq!((text(&s, "state"), text(&s, "last_error.code"), num(&s, "outputs.0.plays_on_s")), ("stopped", "out_of_reach", 90.0));

    // Another output does not hide it.
    ok(rig.call("PUT", "/v1/active-output", &c.body(r#""output_id":"headphones""#)));
    rig.engine().advance(89.5);
    assert_eq!(left(), Value::Num(1.0));
    rig.engine().advance(1.0);
    assert_eq!(left(), Value::Null);
    ok(guard(1));
}
