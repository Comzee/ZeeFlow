// SPDX-License-Identifier: MIT
//! The rules of the control API, without a socket: who is in control, the queue's revision, the levels, the guards, the memory
//! of commands and the status everybody sees. `player/control-api.md` says why each rule is there.
//!
//! [`crate::server`] calls it with one lock held, so commands never overlap. Time comes in as an argument, so the tests own it.

use crate::engine::*;
use crate::json::{number_or_null, push_str, string_or_null};
use crate::keep::choice_json;
use crate::request::*;
use crate::trial::Trial;
use engine_blind::SystemCoins;
use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Commands remembered per session, so that a repeated one is not carried out twice.
const REMEMBERED: usize = 64;
/// How far the level a client saw may be from the real one when it asks for more.
const FROM_TOLERANCE_DB: f32 = 0.5;
/// Decimal levels are not exact in binary: differences are compared with this much room.
const ROUNDING_DB: f32 = 1e-3;
/// While a track plays, how often its position is sent to the event streams.
const POSITION_EVERY: Duration = Duration::from_secs(1);

/// One output as the configuration describes it.
#[derive(Debug, Clone)]
pub struct OutputConfig {
    pub id: Id,
    pub name: String,
    pub limits: OutputLimits,
    /// Largest single raise without `allow_large_step`.
    pub max_step_up_db: f32,
    /// For `/info` only: the engine itself refuses a higher rate.
    pub max_rate_hz: Option<u32>,
}

struct Guard {
    ceiling_db: f32,
    generation: u64,
}

struct OutputState {
    config: OutputConfig,
    /// What this output is set to; its start level until somebody sets another. Lost at a restart on purpose.
    level: Level,
    guard: Option<Guard>,
    /// The highest guard generation seen: it and all below it cannot open anything again.
    generation_used: u64,
}

impl OutputState {
    /// The ceiling in force.
    fn ceiling_db(&self) -> f32 {
        self.guard.as_ref().map_or(self.config.limits.max_db(), |g| g.ceiling_db.min(self.config.limits.max_db()))
    }
}

struct Session {
    id: String,
    client_name: String,
    last_heard: Instant,
    /// Open event streams that named this session.
    streams: usize,
    /// (command id, hash of the request, outcome), oldest first.
    memory: VecDeque<(String, u64, Result<(), Refusal>)>,
}

/// The answer to `POST /v1/session` or the reason for a refusal.
pub type Taken = Result<String, Refusal>;

/// The latest published status.
#[derive(Clone)]
pub struct Published {
    pub seq: u64,
    pub json: Arc<str>,
}

pub struct Host {
    name: String,
    boot_id: String,
    outputs: Vec<OutputState>,
    active: Output,
    session: Option<Session>,
    session_grace: Duration,
    queue: Vec<Item>,
    revision: u64,
    /// The play that a command ended: `stopped_by` tells it from the end of the list.
    ended_by_command: Option<u64>,
    published: Published,
    /// The published status without `seq` and `position_s`, and that position: what a new one is compared with.
    last: (String, f64),
    published_at: Option<Instant>,
    trial: Option<Trial>,
}

fn output_unavailable(why: &str) -> Refusal {
    Refusal::new(503, "output_unavailable", why).later()
}

fn from_engine(e: EngineError) -> Refusal {
    match e {
        EngineError::CurrentMissing => Refusal::new(409, "current_missing", "the row being played is not in the new list"),
        EngineError::TooLate => Refusal::new(409, "too_late", "the next row is already on its way to the output"),
        EngineError::UrlNotAllowed(id) => Refusal::new(422, "url_not_allowed", format!("the address of {id} is not one this host may fetch")),
        EngineError::NoSuchItem => Refusal::new(404, "no_such_item", "no such row in the queue"),
        EngineError::NotCurrent => Refusal::new(409, "expectation_failed", "this row is not the one being played"),
        EngineError::NoSuchOption(kind) => Refusal::new(404, "no_such_option", format!("this host has no such {}", kind.name())),
        EngineError::OptionRefused(why) => Refusal::new(409, "option_refused", why),
        EngineError::OutputUnavailable(why) => output_unavailable(why),
        EngineError::OutOfReach(why) => Refusal::new(409, "out_of_reach", why),
        EngineError::Busy(why) => Refusal::new(503, "busy", why).later(),
    }
}

impl Host {
    /// `outputs` in the engine's order. `boot_id` is new at every start.
    pub fn new(name: String, boot_id: String, outputs: Vec<OutputConfig>, start: Output, session_grace: Duration) -> Host {
        let outputs = outputs.into_iter().map(|config| OutputState { level: config.limits.start(), config, guard: None, generation_used: 0 }).collect();
        Host {
            name,
            boot_id,
            outputs,
            active: start,
            session: None,
            session_grace,
            queue: Vec::new(),
            revision: 0,
            ended_by_command: None,
            published: Published { seq: 0, json: Arc::from("") },
            last: (String::new(), 0.0),
            published_at: None,
            trial: None,
        }
    }

    pub fn active(&self) -> Output {
        self.active
    }

    pub fn find_output(&self, id: &Id) -> Result<Output, Refusal> {
        let i = self.outputs.iter().position(|o| o.config.id == *id).ok_or_else(|| Refusal::new(404, "no_such_output", format!("no output {id}")))?;
        Ok(Output(i as u8))
    }

    fn state(&mut self, o: Output) -> &mut OutputState {
        &mut self.outputs[o.index()]
    }

    // ---- sessions ---------------------------------------------------------------------------------------------------

    /// `new_id` is used only if the session is given.
    pub fn take_session(&mut self, r: SessionRequest, new_id: String, now: Instant) -> Taken {
        if let Some(s) = &self.session {
            let present = s.streams > 0 || now.saturating_duration_since(s.last_heard) < self.session_grace;
            if present && !r.takeover {
                return Err(Refusal::new(409, "session_held", format!("{} is in control", s.client_name)));
            }
        }
        self.session = Some(Session { id: new_id.clone(), client_name: r.client_name, last_heard: now, streams: 0, memory: VecDeque::with_capacity(REMEMBERED) });
        Ok(new_id)
    }

    pub fn session_json(&self, id: &str) -> String {
        format!("{{\"session_id\":{},\"boot_id\":{}}}", string_or_null(Some(id)), string_or_null(Some(&self.boot_id)))
    }

    /// An event stream that named `session_id` opened. Whether it counts for the present session.
    pub fn stream_opened(&mut self, session_id: Option<&str>) -> bool {
        match &mut self.session {
            Some(s) if Some(s.id.as_str()) == session_id => {
                s.streams += 1;
                true
            }
            _ => false,
        }
    }

    /// A stream that counted ended. A session that was taken over meanwhile has its own count.
    pub fn stream_closed(&mut self, session_id: &str, now: Instant) {
        if let Some(s) = self.session.as_mut().filter(|s| s.id == session_id) {
            s.streams = s.streams.saturating_sub(1);
            s.last_heard = now;
        }
    }

    /// Runs `f` for the client in control, once per `command`: a repeat gets the first outcome. `hash` is of the whole request.
    fn command(&mut self, session: &str, command: Option<&str>, hash: u64, now: Instant, f: impl FnOnce(&mut Host) -> Result<(), Refusal>) -> Result<(), Refusal> {
        let Some(s) = self.session.as_mut().filter(|s| s.id == session) else {
            return Err(Refusal::new(409, "superseded", "this session is not in control"));
        };
        s.last_heard = now;
        if let Some((_, h, outcome)) = command.and_then(|c| s.memory.iter().find(|(id, ..)| id == c)) {
            return if *h == hash { outcome.clone() } else { Err(Refusal::new(422, "command_id_reused", "this command_id was used for another request")) };
        }
        let outcome = f(self);
        // A refusal that may go away is not an outcome: the client sends the same command again.
        if let (Some(c), Some(s), false) = (command, self.session.as_mut(), outcome.as_ref().is_err_and(|e| e.retryable)) {
            if s.memory.len() == REMEMBERED {
                s.memory.pop_front();
            }
            s.memory.push_back((c.to_string(), hash, outcome.clone()));
        }
        outcome
    }

    // ---- queue and transport ----------------------------------------------------------------------------------------

    fn check(&self, engine: &dyn Engine, e: &Expect) -> Result<(), Refusal> {
        let failed = |what: String| Err(Refusal::new(409, "expectation_failed", what));
        let out = &self.outputs[self.active.index()];
        if e.output_id.is_some_and(|id| id != out.config.id) {
            return failed(format!("the active output is {}", out.config.id));
        }
        // What was made louder and has not left yet counts too.
        let level = out.level.db().max(engine.loudest_db());
        if e.max_level_db.is_some_and(|max| level as f64 > max + ROUNDING_DB as f64) {
            return failed(format!("{} is at {level} dB", out.config.id));
        }
        if e.guard_generation.is_some() && e.guard_generation != out.guard.as_ref().map(|g| g.generation) {
            return failed(format!("{} has no guard of this generation", out.config.id));
        }
        let serial = engine.status().play_serial;
        if e.play_serial.is_some_and(|s| s != serial) {
            return failed(format!("play_serial is {serial}"));
        }
        Ok(())
    }

    /// Before anything may sound: the active output is the enabled one, and the engine's level is the one this output is to have.
    fn may_sound(&self, engine: &dyn Engine) -> Result<(), Refusal> {
        if engine.output() != Some(self.active) {
            return Err(output_unavailable("the output is muted: choose it again with active-output"));
        }
        if engine.gain().target_db != self.outputs[self.active.index()].level.db() {
            return Err(output_unavailable("the engine is not at the output's level: choose the output again with active-output"));
        }
        Ok(())
    }

    pub fn set_queue(&mut self, engine: &mut dyn Engine, r: QueueRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        let (session, command) = (r.session_id.clone(), r.command_id.clone());
        self.command(&session, Some(&command), hash, now, |h| {
            let max = engine.capabilities().max_queue_items;
            if r.items.len() > max {
                return Err(Refusal::new(422, "too_many_items", format!("at most {max} items")));
            }
            for (i, item) in r.items.iter().enumerate() {
                if r.items[..i].iter().any(|other| other.item_id == item.item_id) {
                    return Err(Refusal::invalid(format!("item_id {} is there twice", item.item_id)));
                }
                if h.queue.iter().any(|held| held.item_id == item.item_id && held != item) {
                    return Err(Refusal::invalid(format!("item_id {} already names another row", item.item_id)));
                }
            }
            if r.queue_revision != h.revision {
                return Err(Refusal::new(409, "stale_queue", format!("the queue is at revision {}", h.revision)));
            }
            h.check(engine, &r.expect)?;
            if let Some(s) = &r.start {
                if !r.items.iter().any(|i| i.item_id == s.item_id) {
                    return Err(Refusal::new(404, "no_such_item", format!("start: {} is not in items", s.item_id)));
                }
                h.may_sound(engine)?;
            }
            let starts = r.start.is_some();
            engine.set_queue(&r.items, r.start).map_err(from_engine)?;
            if starts {
                h.supersede();
            }
            h.queue = r.items;
            h.revision += 1;
            Ok(())
        })
    }

    pub fn transport(&mut self, engine: &mut dyn Engine, r: TransportRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            h.check(engine, &r.expect)?;
            let known = |id: ItemId| h.queue.iter().any(|i| i.item_id == id).then_some(()).ok_or_else(|| Refusal::new(404, "no_such_item", format!("no row {id} in the queue")));
            match r.action {
                Action::Play(at) => {
                    if let Some((id, _)) = at {
                        known(id)?;
                    }
                    h.may_sound(engine)?;
                    match at {
                        Some((item_id, position_s)) => engine.start(Start { item_id, position_s, play: true }),
                        None => engine.resume(),
                    }
                }
                Action::Pause(id) => {
                    if let Some(id) = id {
                        known(id)?;
                        if engine.status().current != Some(id) {
                            return Err(from_engine(EngineError::NotCurrent));
                        }
                    }
                    engine.pause()
                }
                Action::Seek(id, position_s) => {
                    known(id)?;
                    let st = engine.status();
                    if st.current == Some(id) && st.duration_s.is_some_and(|d| position_s > d) {
                        return Err(Refusal::invalid("position_s is after the end of the track"));
                    }
                    engine.seek(id, position_s)
                }
            }
            .map_err(from_engine)?;
            h.supersede();
            Ok(())
        })
    }

    pub fn stop(&mut self, engine: &mut dyn Engine) {
        self.note_end(engine);
        self.supersede();
        engine.stop();
    }

    /// A press in a listening test may still wait for its versions. What was asked for since is the listener's last word.
    fn supersede(&mut self) {
        if let Some(trial) = &mut self.trial {
            trial.superseded();
        }
    }

    /// A command is about to end the play, if there is one.
    fn note_end(&mut self, engine: &dyn Engine) {
        let st = engine.status();
        if st.state != State::Stopped {
            self.ended_by_command = Some(st.play_serial);
        }
    }

    // ---- outputs, levels, guards ------------------------------------------------------------------------------------

    pub fn set_active(&mut self, engine: &mut dyn Engine, r: ActiveOutputRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            let o = h.find_output(&r.output_id)?;
            if o == h.active && h.may_sound(engine).is_ok() {
                return Ok(());
            }
            h.note_end(engine);
            h.supersede();
            activate(engine, o, h.outputs[o.index()].level).map_err(|e| output_unavailable(e.text()))?;
            h.active = o;
            Ok(())
        })
    }

    pub fn set_volume(&mut self, engine: &mut dyn Engine, o: Output, r: VolumeRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        let out = self.state(o);
        let level = out.config.limits.level(r.level_db);
        if matches!(&level, Ok(l) if *l <= out.level) {
            // Quieter needs nobody's leave. A client that names the session in control still gets its retries counted once: a late
            // repeat must not undo what came after it.
            let (Ok(l), session) = (level, r.session_id.as_deref()) else { unreachable!() };
            return match session.filter(|s| self.session.as_ref().is_some_and(|held| held.id == *s)) {
                Some(s) => self.command(s, r.command_id.as_deref(), hash, now, |h| h.apply(engine, o, l)),
                None => self.apply(engine, o, l),
            };
        }
        // The command_id too: without it a raise that arrives a second time, after the user went down again, would go up again.
        let (Some(session), Some(command)) = (r.session_id.as_deref(), r.command_id.as_deref()) else {
            return Err(Refusal::invalid("going louder needs `session_id`, `command_id` and `from_db`"));
        };
        self.command(session, Some(command), hash, now, |h| {
            let out = h.state(o);
            let (now_db, id) = (out.level.db(), out.config.id);
            let ceiling = out.ceiling_db();
            let above = || Refusal::new(409, "above_ceiling", format!("the ceiling of {id} is {ceiling} dB"));
            let level = level.map_err(|e| match e {
                LevelError::AboveMax => above(),
                _ => Refusal::invalid(format!("the lowest level of {id} is {} dB", out.config.limits.min_db())),
            })?;
            if level.db() > ceiling {
                return Err(above());
            }
            let from = r.from_db.ok_or_else(|| Refusal::invalid("going louder needs `from_db`"))? as f32;
            if (from - now_db).abs() > FROM_TOLERANCE_DB + ROUNDING_DB {
                return Err(Refusal::new(409, "level_moved", format!("{id} is at {now_db} dB, not at {from} dB")));
            }
            let most = out.config.max_step_up_db;
            if level.db() - now_db > most + ROUNDING_DB && !r.allow_large_step {
                return Err(Refusal::new(409, "step_too_large", format!("more than {most} dB at once needs `allow_large_step`")));
            }
            h.apply(engine, o, level)
        })
    }

    /// Sets a checked level. On an output that is not in use it only takes effect when that output is chosen.
    fn apply(&mut self, engine: &mut dyn Engine, o: Output, level: Level) -> Result<(), Refusal> {
        if engine.output() == Some(o) {
            engine.set_ceiling(o, self.outputs[o.index()].ceiling_db());
            engine.set_volume(level).map_err(from_engine)?;
            if engine.gain().target_db != level.db() {
                return Err(output_unavailable("the engine did not take the level"));
            }
        }
        self.state(o).level = level;
        Ok(())
    }

    pub fn set_guard(&mut self, engine: &mut dyn Engine, o: Output, r: GuardRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            let out = h.state(o);
            let ceiling_db = narrow_down(r.ceiling_db);
            let same = out.guard.as_ref().filter(|g| g.generation == r.generation);
            match same {
                Some(g) if ceiling_db > g.ceiling_db => return Err(Refusal::new(409, "old_generation", "the same generation may only lower its ceiling")),
                None if r.generation <= out.generation_used => return Err(Refusal::new(409, "old_generation", format!("generation {} was used", out.generation_used))),
                _ => {}
            }
            let (level, id) = (out.level.db(), out.config.id);
            if level > ceiling_db {
                return Err(Refusal::new(409, "above_ceiling", format!("{id} is at {level} dB: lower it first")));
            }
            // Told first: bass and treble come down while the client waits. It stays when the guard is refused here; until the client is back, less is boosted.
            let settled = engine.set_ceiling(o, ceiling_db.min(out.config.limits.max_db()));
            if engine.output() == Some(o) && engine.loudest_db() > ceiling_db {
                return Err(Refusal::new(409, "above_ceiling", format!("{id} still has music on its way out at a higher level")).later());
            }
            if !settled {
                return Err(Refusal::new(409, "above_ceiling", format!("bass and treble of {id} are still coming down from a higher level")).later());
            }
            if engine.plays_on(o).is_some_and(|p| p.level_db > ceiling_db) {
                return Err(Refusal::new(409, "above_ceiling", format!("the target of {id} still plays from its memory, at a higher level")).later());
            }
            out.guard = Some(Guard { ceiling_db, generation: r.generation });
            out.generation_used = r.generation;
            Ok(())
        })
    }

    pub fn set_dsp(&mut self, engine: &mut dyn Engine, o: Output, r: DspRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            if r.when == Apply::Now && o == h.active && engine.status().state != State::Stopped {
                h.may_sound(engine)?;
            }
            engine.set_dsp(o, &r.choose, r.when).map_err(from_engine)
        })
    }

    /// The options of one output. `kept`: whether a choice outlives a restart.
    pub fn dsp_json(&self, engine: &dyn Engine, o: Output, kept: bool) -> String {
        let chosen = engine.dsp(o).chosen;
        let mut j = format!("{{\"output_id\":\"{}\",\"kept\":{kept},\"kinds\":[", self.outputs[o.index()].config.id);
        let mut first = true;
        for (kind, options) in engine.dsp_options(o) {
            let Some((_, id)) = chosen.iter().find(|c| c.0 == kind).filter(|_| !options.is_empty()) else { continue };
            let _ = write!(j, "{}{{\"kind\":\"{}\",\"chosen\":\"{id}\",\"options\":[", if first { "" } else { "," }, kind.name());
            first = false;
            for (i, x) in options.iter().enumerate() {
                let cost = match x.cost {
                    Cost::Low => "low",
                    Cost::Medium => "medium",
                    Cost::High => "high",
                    Cost::Extreme => "extreme",
                };
                let share = x.cpu_share.filter(|s| s.is_finite() && *s >= 0.0);
                let _ = write!(
                    j,
                    "{}{{\"id\":\"{}\",\"name\":{},\"summary\":{},\"group\":{},\"rates_hz\":[{}],\"cost\":\"{cost}\",\"cpu_share\":{},\"cpu_share_from\":{},\"recommended\":{},\"refused\":{}}}",
                    if i > 0 { "," } else { "" },
                    x.id,
                    string_or_null(Some(&x.name)),
                    string_or_null(Some(&x.summary)),
                    string_or_null(Some(&x.group)),
                    x.rates_hz.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
                    number_or_null(share),
                    string_or_null(share.map(|_| if x.cpu_share_here { "host" } else { "author" })),
                    x.recommended,
                    string_or_null(x.refused.as_deref())
                );
            }
            j.push_str("]}");
        }
        j.push_str("]}");
        j
    }

    /// Every output's present choice, in the engine's order.
    pub fn dsp_choices(&self, engine: &dyn Engine) -> Vec<Vec<(DspKind, Id)>> {
        (0..self.outputs.len()).map(|i| engine.dsp(Output(i as u8)).chosen).collect()
    }

    // ---- listening test ---------------------------------------------------------------------------------------------

    pub fn prepare_listening(&mut self, engine: &mut dyn Engine, r: ListeningRequest, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            h.may_sound(engine)?;
            h.trial = None;
            engine.listening_prepare(r.compare.clone()).map_err(from_engine)?;
            h.trial = Some(Trial::new(r.compare, now));
            Ok(())
        })
    }

    pub fn listening_act(&mut self, engine: &mut dyn Engine, r: ListeningAct, hash: u64, now: Instant) -> Result<(), Refusal> {
        self.command(&r.session_id, Some(&r.command_id), hash, now, |h| {
            let Some(act) = r.act else {
                h.trial = None;
                engine.listening_end();
                return Ok(());
            };
            h.may_sound(engine)?;
            let trial = h.trial.as_mut().ok_or_else(|| Refusal::new(409, "no_test", "no listening test is prepared"))?;
            let mut coins = SystemCoins::open().map_err(|_| Refusal::new(503, "busy", "no random numbers").later())?;
            trial.act(engine, act, &mut coins, now, from_engine)
        })
    }

    pub fn has_test(&self) -> bool {
        self.trial.is_some()
    }
    /// Lets go of a listening test that nobody takes any more. To be called now and then.
    pub fn look_after(&mut self, engine: &mut dyn Engine, now: Instant) {
        let may = self.may_sound(engine).is_ok();
        if let Some(trial) = &mut self.trial {
            trial.look(engine, may, now);
        }
    }

    pub fn listening_json(&mut self, engine: &dyn Engine) -> String {
        if let Some(trial) = &mut self.trial {
            trial.listened(engine);
        }
        Trial::json(self.trial.as_ref(), engine)
    }

    /// Ends the guard of exactly this generation. Its number is the leave to do so: no session is needed.
    pub fn end_guard(&mut self, o: Output, generation: u64) -> Result<(), Refusal> {
        let out = self.state(o);
        match &out.guard {
            Some(g) if g.generation == generation => out.guard = None,
            // A repeat: that guard has ended.
            None if out.generation_used == generation => {}
            _ => return Err(Refusal::new(409, "old_generation", format!("{} has no guard of generation {generation}", out.config.id))),
        }
        Ok(())
    }

    /// Tells the engine the ceiling in force, after a guard has ended.
    pub fn tell_ceiling(&self, engine: &mut dyn Engine, o: Output) {
        engine.set_ceiling(o, self.outputs[o.index()].ceiling_db());
    }

    // ---- what clients see -------------------------------------------------------------------------------------------

    pub fn info_json(&self, engine: &dyn Engine) -> String {
        let caps = engine.capabilities();
        let list = |words: &[String]| words.iter().map(|w| string_or_null(Some(w))).collect::<Vec<_>>().join(",");
        let mut features = vec!["guard".to_string()];
        features.extend(caps.features);
        if self.dsp_choices(engine).iter().any(|c| !c.is_empty()) {
            features.push("dsp".into());
        }
        let mut j = format!(
            "{{\"name\":{},\"api_version\":\"1.0\",\"boot_id\":{},\"features\":[{}],\"max_queue_items\":{},",
            string_or_null(Some(&self.name)),
            string_or_null(Some(&self.boot_id)),
            list(&features),
            caps.max_queue_items
        );
        if let Some(max) = caps.max_track_bytes {
            let _ = write!(j, "\"max_track_bytes\":{max},");
        }
        let _ = write!(j, "\"formats\":[{}],\"outputs\":[", list(&caps.formats));
        for (i, o) in self.outputs.iter().enumerate() {
            let (c, l) = (&o.config, &o.config.limits);
            let _ = write!(
                j,
                "{}{{\"output_id\":\"{}\",\"name\":{},\"min_db\":{},\"max_db\":{},\"start_db\":{},\"max_step_up_db\":{},\"max_rate_hz\":{},\"preload\":{}}}",
                if i > 0 { "," } else { "" },
                c.id,
                string_or_null(Some(&c.name)),
                l.min_db(),
                l.max_db(),
                l.start_db(),
                c.max_step_up_db,
                number_or_null(c.max_rate_hz),
                engine.preloads(Output(i as u8))
            );
        }
        j.push_str("]}");
        j
    }

    /// Everything of the status after `position_s`, and the position in whole milliseconds.
    fn render(&self, engine: &dyn Engine) -> (String, f64) {
        // Before the state: what a target begins to play between the two is told a moment later, and never as the rest of an older play while this one loads.
        // Whole seconds: a finer number would make a new status all the time.
        let plays_on: Vec<_> = (0..self.outputs.len()).map(|i| engine.plays_on(Output(i as u8)).map(|p| p.left_s.max(0.0).ceil() as u64)).collect();
        let st = engine.status();
        let state = match st.state {
            State::Stopped => "stopped",
            State::Loading => "loading",
            State::Playing => "playing",
            State::Paused => "paused",
            State::Waiting => "waiting",
        };
        let stopped_by = match (st.state, &st.last_error) {
            (State::Stopped, Some(_)) => "\"error\"",
            (State::Stopped, None) if st.play_serial == 0 => "null",
            (State::Stopped, None) if self.ended_by_command == Some(st.play_serial) => "\"command\"",
            (State::Stopped, None) => "\"end\"",
            _ => "null",
        };
        let id = |i: Option<ItemId>| string_or_null(i.as_ref().map(Id::as_str));
        let session = self.session.as_ref();
        let mut j = format!(
            "\"session\":{{\"session_id\":{},\"client_name\":{}}},\"state\":\"{state}\",\"stopped_by\":{stopped_by},\"active_output_id\":\"{}\",\"play_serial\":{},\"current_item_id\":{},\"duration_s\":{},",
            string_or_null(session.map(|s| s.id.as_str())),
            string_or_null(session.map(|s| s.client_name.as_str())),
            self.outputs[self.active.index()].config.id,
            st.play_serial,
            id(st.current),
            number_or_null(st.duration_s.map(millis)),
        );
        match st.source {
            Some(f) => drop(write!(j, "\"source\":{{\"rate_hz\":{},\"bits\":{},\"channels\":{}}},", f.rate_hz, f.bits, f.channels)),
            None => j.push_str("\"source\":null,"),
        }
        let _ = write!(j, "\"output_rate_hz\":{},\"underruns\":{},\"queue\":{{\"revision\":{},\"items\":[", number_or_null(st.output_rate_hz), st.underruns, self.revision);
        for (i, item) in self.queue.iter().enumerate() {
            let load = match st.loads.get(i).copied().unwrap_or(Load::None) {
                Load::None => "none",
                Load::Loading => "loading",
                Load::Ready => "ready",
                Load::Failed => "failed",
            };
            let _ = write!(j, "{}{{\"item_id\":\"{}\",\"load\":\"{load}\"}}", if i > 0 { "," } else { "" }, item.item_id);
        }
        j.push_str("]},\"outputs\":[");
        for (i, o) in self.outputs.iter().enumerate() {
            let _ = write!(j, "{}{{\"output_id\":\"{}\",\"level_db\":{},\"ceiling_db\":{},\"guard\":", if i > 0 { "," } else { "" }, o.config.id, o.level.db(), o.ceiling_db());
            match &o.guard {
                Some(g) => drop(write!(j, "{{\"ceiling_db\":{},\"generation\":{}}}", g.ceiling_db, g.generation)),
                None => j.push_str("null"),
            }
            let _ = write!(j, ",\"plays_on_s\":{}", number_or_null(plays_on[i]));
            let dsp = engine.dsp(Output(i as u8));
            if !dsp.chosen.is_empty() {
                let _ = write!(j, ",\"dsp\":{{\"chosen\":{},\"pending\":{}}}", choice_json(&dsp.chosen), dsp.pending);
            }
            j.push('}');
        }
        j.push_str("],\"last_error\":");
        match &st.last_error {
            None => j.push_str("null"),
            Some(e) => {
                let code = match e.code {
                    PlayErrorCode::FetchFailed => "fetch_failed",
                    PlayErrorCode::BadAudio => "bad_audio",
                    PlayErrorCode::TrackTooLarge => "track_too_large",
                    PlayErrorCode::RateNotSupported => "rate_not_supported",
                    PlayErrorCode::DspFailed => "dsp_failed",
                    PlayErrorCode::OutputLost => "output_lost",
                    PlayErrorCode::OutOfReach => "out_of_reach",
                };
                let _ = write!(j, "{{\"code\":\"{code}\",\"detail\":");
                push_str(&mut j, &e.detail);
                let _ = write!(j, ",\"item_id\":{},\"play_serial\":{}}}", id(e.item_id), e.play_serial);
            }
        }
        j.push('}');
        (j, millis(st.position_s))
    }

    /// The status now. `seq` goes up when anything in it changed. With `positions` false, a position that merely moved on counts
    /// as a change once per second only: that is the pace of the event streams.
    pub fn publish(&mut self, engine: &dyn Engine, positions: bool, now: Instant) -> Published {
        let (rest, position) = self.render(engine);
        let due = positions || self.published_at.is_none_or(|t| now.saturating_duration_since(t) >= POSITION_EVERY);
        if rest != self.last.0 || (position != self.last.1 && due) {
            let seq = self.published.seq + 1;
            let mut j = String::with_capacity(rest.len() + 96);
            j.push_str("{\"boot_id\":");
            push_str(&mut j, &self.boot_id);
            let _ = write!(j, ",\"seq\":{seq},\"position_s\":{position},{rest}");
            self.published = Published { seq, json: Arc::from(j) };
            self.last = (rest, position);
            self.published_at = Some(now);
        }
        self.published.clone()
    }

    pub fn published(&self) -> Published {
        self.published.clone()
    }

    /// The `id` of an event: the boot and the number.
    pub fn event_id(&self, seq: u64) -> String {
        format!("{}-{seq}", self.boot_id)
    }
}

/// Seconds, rounded to whole milliseconds; a number that is none is 0.
fn millis(s: f64) -> f64 {
    if s.is_finite() && s > 0.0 { (s * 1000.0).round() / 1000.0 } else { 0.0 }
}
