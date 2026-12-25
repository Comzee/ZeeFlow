// SPDX-License-Identifier: MIT
//! The blind listening test in the host: it holds the sealed order ([`engine_blind::Session`]) and turns "play X" into a version for the engine.
//! What X was leaves this file when the test is over, and not before: no answer, no status and no event has anything in it that depends on it.
//!
//! The rules are in `docs/dsp/listening-test.md`, the interface in `player/control-api.md`, section "Listening test".

use crate::engine::*;
use crate::json::{number_or_null, string_or_null};
use crate::keep::choice_json;
use crate::request::{Act, Refusal};
use engine_blind::{Button, Coins, Limits, Phase, Plan, Refused, Session, Side, Task, Verdict};
use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shares of right answers, or of votes, for which the odds are shown.
const SHARES: [f64; 4] = [0.6, 0.7, 0.8, 0.9];
/// So long after the last press the listener is taken to have left.
// SOURCE: own | chosen: longer than anybody thinks about one round, short enough for a passage that plays to nobody and up to 1 GiB held for it
pub const LEFT_ALONE: Duration = Duration::from_secs(600);
/// The largest difference beside the music that masking may still hide: 12 dB less than the model's caution, as in the engine's search.
const CAUTION_DB: f64 = 12.0;

pub struct Trial {
    /// B as it was asked for.
    ask: Compare,
    run: Option<Run>,
    /// The last press, or the end of the preparation.
    pressed: Instant,
    /// The versions were let go of, because nobody pressed anything.
    left_alone: bool,
}

struct Run {
    session: Session,
    report: Option<Arc<ListeningReport>>,
    began: Instant,
    /// How the last answer of the check was.
    last: Option<bool>,
    sound: Sound,
}

/// What became of the last press.
#[derive(Clone, Copy, PartialEq)]
enum Sound {
    /// The engine did not take it, or another command came behind it.
    Refused,
    /// The versions are being made again, and it plays when they are there.
    Waits,
    /// On its way.
    Asked,
    Heard,
}

fn refusal(r: Refused) -> Refusal {
    match r {
        Refused::Over => Refusal::new(409, "test_over", "the test is over"),
        Refused::NoSuchButton => Refusal::invalid("this part of the test has no such button"),
        Refused::NotListened => Refusal::new(409, "not_listened", "listen first: to X in an ABX test, to both in a preference test"),
    }
}

fn no_test() -> Refusal {
    Refusal::new(409, "no_test", "no listening test is under way")
}

impl Run {
    /// The engine's number for what is to be heard now.
    fn version(&self) -> usize {
        match (self.session.sounds(), self.session.phase()) {
            (Side::A, _) => 0,
            (Side::B, Phase::Control(step)) => 2 + step,
            (Side::B, _) => 1,
        }
    }
}

impl Trial {
    pub fn new(ask: Compare, now: Instant) -> Trial {
        Trial { ask, run: None, pressed: now, left_alone: false }
    }

    /// To be called now and then. A press that waited for the versions plays, if there `may` be sound. Somebody closed the page and left: the music stops,
    /// the memory is free again, and a test under way is given up.
    pub fn look(&mut self, engine: &mut dyn Engine, may: bool, now: Instant) {
        let stage = engine.listening().stage;
        match stage {
            ListeningStage::None => return,
            ListeningStage::Preparing(..) => self.pressed = now,
            _ => {
                if self.waits() {
                    self.superseded();
                    if may && stage == ListeningStage::Ready {
                        // Refused: nothing plays, and the next press tells why.
                        let _ = self.sound(engine, |_| no_test());
                    }
                }
            }
        }
        if now.saturating_duration_since(self.pressed) < LEFT_ALONE {
            return;
        }
        engine.listening_end();
        self.left_alone = true;
        if let Some(run) = &mut self.run {
            run.session.end();
        }
    }

    fn waits(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.sound == Sound::Waits)
    }
    /// Another command than one of the test was carried out: a press that still waits plays no more by itself.
    pub fn superseded(&mut self) {
        if let Some(run) = self.run.as_mut().filter(|r| r.sound == Sound::Waits) {
            run.sound = Sound::Refused;
        }
    }

    /// Plays what the listener's button stands for. The same calls for every button. The version goes with the start itself: an order behind it would be
    /// lost while the track loads, and another version than the one asked for would play.
    fn sound(&mut self, engine: &mut dyn Engine, from: fn(EngineError) -> Refusal) -> Result<(), Refusal> {
        let run = self.run.as_mut().ok_or_else(no_test)?;
        run.sound = Sound::Refused;
        if engine.listening().stage != ListeningStage::Playing {
            match engine.listening_play(run.version()) {
                Ok(()) => run.sound = Sound::Asked,
                // Something else was played, and the versions are being made again: that is told as progress, and nothing has gone wrong.
                Err(_) if matches!(engine.listening().stage, ListeningStage::Preparing(..)) => run.sound = Sound::Waits,
                Err(e) => return Err(from(e)),
            }
            return Ok(());
        }
        // First the version, so that nothing of the one before is heard behind a pause.
        engine.listening_sound(run.version()).map_err(from)?;
        engine.resume().map_err(from)?;
        run.sound = Sound::Asked;
        Ok(())
    }

    /// Takes note of what has been heard since: a round counts only when what is hidden in it was played, and not when it was asked for. To be called
    /// before anything is told.
    pub fn listened(&mut self, engine: &dyn Engine) {
        if let Some(run) = self.run.as_mut().filter(|r| r.sound == Sound::Asked) {
            if engine.listening_heard() {
                run.sound = Sound::Heard;
                run.session.heard();
            }
        }
    }

    pub fn act(&mut self, engine: &mut dyn Engine, act: Act, coins: &mut dyn Coins, now: Instant, from: fn(EngineError) -> Refusal) -> Result<(), Refusal> {
        self.pressed = now;
        self.listened(engine);
        if let Act::Begin(task, rounds) = act {
            if self.run.as_ref().is_some_and(|r| r.session.phase() != Phase::Over) {
                return Err(Refusal::new(409, "test_runs", "a test is under way: end it first"));
            }
            if self.left_alone {
                return Err(Refusal::new(409, "not_ready", "nothing was pressed for 10 minutes, so the two versions were let go of: make them again"));
            }
            let l = engine.listening();
            let report = l.report.filter(|_| matches!(l.stage, ListeningStage::Ready | ListeningStage::Playing | ListeningStage::LetGo)).ok_or_else(|| Refusal::new(409, "not_ready", "the two versions are not ready"))?;
            let session = Session::new(Plan { task, rounds, steps: report.steps.len() }, coins).map_err(Refusal::invalid)?;
            let before = self.run.replace(Run { session, report: Some(report), began: now, last: None, sound: Sound::Refused });
            return self.sound(engine, from).inspect_err(|_| self.run = before);
        }
        let run = self.run.as_mut().ok_or_else(no_test)?;
        let session = &mut run.session;
        match act {
            Act::Begin(..) => {}
            Act::Listen(button) => {
                session.select(button).map_err(refusal)?;
            }
            Act::Answer(button) => run.last = session.answer(button, now.saturating_duration_since(run.began).as_secs_f64()).map_err(refusal)?,
            Act::SkipCheck => {
                session.leave_control();
                run.last = None;
            }
            Act::GiveUp => session.end(),
        }
        if run.session.phase() == Phase::Over {
            // The versions stay, for another test with them, until the test is closed.
            run.sound = Sound::Refused;
            return if engine.listening().stage == ListeningStage::Playing { engine.pause().map_err(from) } else { Ok(()) };
        }
        self.sound(engine, from)
    }

    /// Everything a page needs. While rounds are to come, nothing in it depends on what is hidden.
    pub fn json(trial: Option<&Trial>, engine: &dyn Engine) -> String {
        let l = engine.listening();
        let run = trial.and_then(|t| t.run.as_ref());
        let phase = run.map(|r| r.session.phase());
        let stage = match (phase, &l.stage) {
            (Some(Phase::Control(_)), _) => "check",
            (Some(Phase::Rounds), _) => "rounds",
            (Some(Phase::Over), _) => "over",
            (None, ListeningStage::None) => "none",
            (None, ListeningStage::Preparing(..)) => "preparing",
            (None, ListeningStage::Ready | ListeningStage::Playing | ListeningStage::LetGo) => "ready",
            (None, ListeningStage::Failed(_)) => "failed",
        };
        let (progress, why) = match &l.stage {
            ListeningStage::Preparing(share, doing) => (format!("{{\"share\":{share:.3},\"doing\":{}}}", string_or_null(Some(doing))), None),
            ListeningStage::Failed(why) => ("null".into(), Some(why.as_str())),
            // For the moment until the press plays.
            ListeningStage::Ready if trial.is_some_and(Trial::waits) => ("{\"share\":1,\"doing\":\"starting\"}".into(), None),
            _ => ("null".into(), None),
        };
        let mut j = format!("{{\"stage\":\"{stage}\",\"playing\":{},\"left_alone\":{},\"progress\":{progress},\"why\":{},", l.stage == ListeningStage::Playing, trial.is_some_and(|t| t.left_alone), string_or_null(why));
        let parts = engine.listening_parts();
        for (name, list) in [("leave_out", &parts.leave_out), ("limiters", &parts.limiters)] {
            let _ = write!(j, "\"{name}\":[{}],", list.iter().map(|(id, title)| format!("{{\"id\":{},\"name\":{}}}", string_or_null(Some(id)), string_or_null(Some(title)))).collect::<Vec<_>>().join(","));
        }
        let _ = write!(j, "\"lengths\":{},\"b\":{},", lengths(), trial.map_or("null".into(), |t| ask_json(&t.ask)));
        let report = run.and_then(|r| r.report.as_ref()).or(l.report.as_ref());
        let _ = write!(j, "\"report\":{},", report.map_or("null".into(), |r| report_json(r)));
        let _ = write!(j, "\"session\":{},\"result\":{}}}", run.map_or("null".into(), session_json), run.map_or("null".into(), result_json));
        j
    }
}

/// For each length of a test: how often somebody who hears nothing is told "heard", and how often somebody is who is right in 60, 70, 80 or 90 % of
/// rounds. Counted out once.
fn lengths() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        let odds = |rounds: usize, preference: bool| {
            let Some(l) = Limits::of(rounds, preference) else { return "null".to_string() };
            let guess = l.rates(0.5);
            let finds: Vec<String> = SHARES.iter().map(|p| format!("{:.4}", l.rates(*p).heard)).collect();
            format!("{{\"guesser\":{:.4},\"finds\":[{}],\"mean_rounds\":{:.1}}}", guess.heard + guess.other, finds.join(","), guess.mean_rounds)
        };
        let all: Vec<String> = Limits::lengths().map(|n| format!("{{\"rounds\":{n},\"abx\":{},\"preference\":{}}}", odds(n, false), odds(n, true))).collect();
        format!("[{}]", all.join(","))
    })
}

fn ask_json(a: &Compare) -> String {
    let choose: Vec<String> = a.choose.iter().map(|(k, id)| format!("\"{}\":\"{id}\"", k.name())).collect();
    let leave: Vec<String> = a.leave_out.iter().map(|n| string_or_null(Some(n))).collect();
    format!("{{\"choose\":{{{}}},\"leave_out\":[{}],\"limiter\":{},\"volume_db\":{}}}", choose.join(","), leave.join(","), string_or_null(a.limiter.as_deref()), a.volume_db)
}

fn finite(x: f64) -> String {
    number_or_null(Some(x).filter(|x| x.is_finite()).map(|x| (x * 1e4).round() / 1e4))
}

/// The largest difference in dB against the threshold of hearing, and the share of rounds in which a listener is right who is as good as the model's, hears
/// nothing else and makes no slips: the level view counts d' itself, noise beside the music counts by power.
pub fn expected(r: &ListeningReport) -> (f64, f64) {
    let db = |s: ListeningSpot| s.map_or(f64::NEG_INFINITY, |s| s.0);
    let beside = db(r.noise).max(db(r.burst));
    let d = 10f64.powf(db(r.level) / 20.0).max(10f64.powf((beside - CAUTION_DB) / 10.0));
    (beside.max(db(r.level)), engine_blind::expected_share(d))
}

fn report_json(r: &ListeningReport) -> String {
    let spot = |s: ListeningSpot| s.map_or("null".into(), |(db, hz, at)| format!("{{\"db\":{},\"hz\":{},\"at_s\":{}}}", finite(db), finite(hz), finite(at)));
    let (worst, best_share) = expected(r);
    let steps: Vec<String> = r.steps.iter().map(|(kind, size, over)| format!("{{\"kind\":\"{kind}\",\"size\":{size},\"over_db\":{}}}", finite(*over))).collect();
    let others: Vec<String> = r.others.iter().map(|(at, db)| format!("{{\"from_s\":{},\"db\":{}}}", finite(*at), finite(*db))).collect();
    format!(
        "{{\"a\":{},\"from_s\":{},\"to_s\":{},\"looked_at\":{},\"others\":[{}],\"same\":{},\"worst_db\":{},\"music_db\":{},\"best_share\":{},\"noise\":{},\"burst\":{},\"level\":{},\"down_db\":[{},{}],\"left_db\":{},\"left_lu\":{},\"late_us\":{},\"dips\":{},\"loud_db_spl\":{},\"steps\":[{}]}}",
        choice_json(&r.a),
        finite(r.from_s),
        finite(r.to_s),
        r.looked_at.map_or("null".into(), finite),
        others.join(","),
        r.same,
        finite(worst),
        r.music_db.map_or("null".into(), finite),
        finite(best_share),
        spot(r.noise),
        spot(r.burst),
        spot(r.level),
        finite(r.down_db[0]),
        finite(r.down_db[1]),
        finite(r.left_db),
        r.left_lu.map_or("null".into(), finite),
        finite(r.late_us),
        r.dips,
        r.loud_spl,
        steps.join(",")
    )
}

fn button_name(b: Button) -> &'static str {
    match b {
        Button::A => "a",
        Button::B => "b",
        Button::X => "x",
        Button::Y => "y",
        Button::One => "one",
        Button::Two => "two",
    }
}
pub fn button(name: &str) -> Option<Button> {
    [Button::A, Button::B, Button::X, Button::Y, Button::One, Button::Two].into_iter().find(|b| button_name(*b) == name)
}

fn session_json(r: &Run) -> String {
    let s = &r.session;
    let step = match s.phase() {
        Phase::Control(step) => Some(step),
        _ => None,
    };
    let task = if s.plan().task == Task::Abx { "abx" } else { "preference" };
    let checks: Vec<String> = s.checks().iter().map(|c| format!("{{\"right\":{},\"rounds\":{},\"passed\":{}}}", c.right, c.rounds, c.passed)).collect();
    format!(
        "{{\"task\":\"{task}\",\"rounds\":{},\"seal\":\"{}\",\"step\":{},\"round\":{},\"button\":\"{}\",\"heard\":{},\"may_answer\":{},\"last_right\":{},\"checks\":[{}]}}",
        s.plan().rounds,
        s.seal(),
        number_or_null(step),
        s.round(),
        button_name(s.selected()),
        r.sound == Sound::Heard,
        s.may_answer(),
        r.last.map_or("null", |x| if x { "true" } else { "false" }),
        checks.join(",")
    )
}

fn result_json(r: &Run) -> String {
    let (Some(o), Some((rounds, key))) = (r.session.outcome(), r.session.opened()) else { return "null".into() };
    let verdict = match o.verdict {
        Verdict::Heard => "heard",
        Verdict::NotHeard => "not_heard",
        Verdict::PrefersA => "prefers_a",
        Verdict::PrefersB => "prefers_b",
        Verdict::NoPreference => "no_preference",
        Verdict::Unfinished => "unfinished",
    };
    let side = |s: Side| if s == Side::A { "a" } else { "b" };
    let range = |i: Option<engine_blind::Interval>| i.map_or("null".into(), |i| format!("{{\"low\":{:.4},\"high\":{:.4}}}", i.low, i.high));
    let opened: Vec<String> = rounds.iter().map(|x| format!("{{\"hidden\":\"{}\",\"said\":\"{}\",\"at_s\":{:.1}}}", side(x.hidden), side(x.said), x.at_s)).collect();
    format!(
        "{{\"verdict\":\"{verdict}\",\"right\":{},\"rounds\":{},\"luck\":{},\"share\":{},\"heard_share\":{},\"check_step\":{},\"says_nothing\":{},\"swapped\":{},\"key\":{},\"opened\":[{}]}}",
        o.right,
        o.rounds,
        o.luck.map_or("null".into(), |l| format!("{l:.5}")),
        range(o.share),
        range(o.heard_share().filter(|_| r.session.plan().task == Task::Abx)),
        number_or_null(o.control),
        o.says_nothing(),
        o.swapped,
        string_or_null(Some(key)),
        opened.join(",")
    )
}
