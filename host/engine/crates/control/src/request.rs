// SPDX-License-Identifier: MIT
//! Request bodies of the control API as Rust types: every field checked as `player/control-api.openapi.yaml` has it.
//!
//! A field that is not in the schema is refused (`unknown_field`), never ignored: a host that ignored a new safety field would
//! play without it.

use crate::engine::{Apply, DspKind, Id, Item, ItemId, Start, URL_MAX};
use crate::json::{self, Value};

/// Why a request is not carried out: the parts of a Problem that are ours to choose.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub status: u16,
    pub code: &'static str,
    pub detail: String,
    /// The same request may work later. Such a refusal is not remembered for its `command_id`.
    pub retryable: bool,
}

impl Refusal {
    pub fn new(status: u16, code: &'static str, detail: impl Into<String>) -> Refusal {
        Refusal { status, code, detail: detail.into(), retryable: false }
    }
    pub fn later(mut self) -> Refusal {
        self.retryable = true;
        self
    }
    pub fn invalid(detail: impl Into<String>) -> Refusal {
        Refusal::new(422, "invalid", detail)
    }
}

type Parsed<T> = Result<T, Refusal>;

/// An object's fields, each taken once by name.
struct Fields(Vec<(String, Value)>);

impl Fields {
    fn new(v: Value, what: &str, allowed: &[&str]) -> Parsed<Fields> {
        let Value::Obj(fields) = v else { return Err(Refusal::invalid(format!("{what} is not an object"))) };
        match fields.iter().find(|(n, _)| !allowed.contains(&n.as_str())) {
            Some((n, _)) => Err(Refusal::new(422, "unknown_field", format!("{what} has no field `{}`", n.chars().take(64).collect::<String>()))),
            None => Ok(Fields(fields)),
        }
    }
    fn take(&mut self, name: &str) -> Option<Value> {
        let i = self.0.iter().position(|(n, _)| n == name)?;
        Some(self.0.swap_remove(i).1)
    }
    /// The field through `read`, which says `None` when the value does not fit.
    fn optional<T>(&mut self, name: &str, wants: &str, read: impl FnOnce(Value) -> Option<T>) -> Parsed<Option<T>> {
        match self.take(name) {
            None => Ok(None),
            Some(v) => read(v).map(Some).ok_or_else(|| Refusal::invalid(format!("`{name}` must be {wants}"))),
        }
    }
    fn text(&mut self, name: &str, min: usize, max: usize) -> Parsed<Option<String>> {
        self.optional(name, &format!("text of {min} to {max} characters"), |v| match v {
            Value::Str(s) if (min..=max).contains(&s.chars().count()) => Some(s),
            _ => None,
        })
    }
    fn id(&mut self, name: &str) -> Parsed<Option<Id>> {
        self.optional(name, "1 to 64 letters, digits, `.`, `_` or `-`", |v| match v {
            Value::Str(s) => Id::new(&s),
            _ => None,
        })
    }
    fn number(&mut self, name: &str, min: f64, max: f64) -> Parsed<Option<f64>> {
        self.optional(name, &format!("a number from {min} to {max}"), |v| match v {
            Value::Num(n) if min <= n && n <= max => Some(n),
            _ => None,
        })
    }
    /// A whole number up to 2^53, the largest every JSON reader keeps exactly.
    fn whole(&mut self, name: &str, min: u64) -> Parsed<Option<u64>> {
        self.optional(name, &format!("a whole number from {min}"), |v| match v {
            Value::Num(n) if n.fract() == 0.0 && min as f64 <= n && n <= WHOLE_MAX as f64 => Some(n as u64),
            _ => None,
        })
    }
    fn flag(&mut self, name: &str) -> Parsed<Option<bool>> {
        self.optional(name, "true or false", |v| match v {
            Value::Bool(b) => Some(b),
            _ => None,
        })
    }
    fn session(&mut self) -> Parsed<Option<String>> {
        self.text("session_id", 16, 64)
    }
    fn command(&mut self) -> Parsed<Option<String>> {
        self.text("command_id", 8, 64)
    }
}

pub const WHOLE_MAX: u64 = 9_007_199_254_740_991;

fn need<T>(name: &str, v: Option<T>) -> Parsed<T> {
    v.ok_or_else(|| Refusal::invalid(format!("`{name}` is missing")))
}

fn body(bytes: &[u8]) -> Parsed<Value> {
    json::parse(bytes).map_err(Refusal::invalid)
}

/// The conditions a command is carried out under.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Expect {
    pub output_id: Option<Id>,
    pub max_level_db: Option<f64>,
    pub guard_generation: Option<u64>,
    pub play_serial: Option<u64>,
}

fn expect(v: Option<Value>) -> Parsed<Expect> {
    let Some(v) = v else { return Ok(Expect::default()) };
    let mut f = Fields::new(v, "`expect`", &["output_id", "max_level_db", "guard_generation", "play_serial"])?;
    Ok(Expect {
        output_id: f.id("output_id")?,
        max_level_db: f.number("max_level_db", -120.0, 0.0)?,
        guard_generation: f.whole("guard_generation", 1)?,
        play_serial: f.whole("play_serial", 0)?,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionRequest {
    pub client_name: String,
    pub takeover: bool,
}

impl SessionRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<SessionRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["client_name", "takeover"])?;
        Ok(SessionRequest { client_name: need("client_name", f.text("client_name", 1, 64)?)?, takeover: f.flag("takeover")?.unwrap_or(false) })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueueRequest {
    pub session_id: String,
    pub command_id: String,
    pub queue_revision: u64,
    pub items: Vec<Item>,
    pub start: Option<Start>,
    pub expect: Expect,
}

/// Longest position or duration taken: a week, in seconds. It keeps every product with a sample rate exact.
const SECONDS_MAX: f64 = 604_800.0;

fn item(v: Value) -> Parsed<Item> {
    let mut f = Fields::new(v, "an item", &["item_id", "url", "mime", "size_bytes", "duration_s", "trim_db", "title", "artist", "album"])?;
    Ok(Item {
        item_id: need("item_id", f.id("item_id")?)?,
        url: need("url", f.text("url", 1, URL_MAX)?)?,
        trim_db: f.number("trim_db", -60.0, 0.0)?.unwrap_or(0.0) as f32 + 0.0,
        mime: f.text("mime", 1, 100)?,
        size_bytes: f.whole("size_bytes", 1)?,
        duration_s: f.number("duration_s", 0.0, SECONDS_MAX)?,
        title: f.text("title", 0, 512)?,
        artist: f.text("artist", 0, 512)?,
        album: f.text("album", 0, 512)?,
    })
}

impl QueueRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<QueueRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "queue_revision", "items", "start", "expect"])?;
        let Some(Value::Arr(items)) = f.take("items") else { return Err(Refusal::invalid("`items` must be a list")) };
        let start = match f.take("start") {
            None => None,
            Some(v) => {
                let mut s = Fields::new(v, "`start`", &["item_id", "position_s", "play"])?;
                Some(Start {
                    item_id: need("item_id", s.id("item_id")?)?,
                    position_s: s.number("position_s", 0.0, SECONDS_MAX)?.unwrap_or(0.0),
                    play: need("play", s.flag("play")?)?,
                })
            }
        };
        Ok(QueueRequest {
            session_id: need("session_id", f.session()?)?,
            command_id: need("command_id", f.command()?)?,
            queue_revision: need("queue_revision", f.whole("queue_revision", 0)?)?,
            items: items.into_iter().map(item).collect::<Parsed<_>>()?,
            start,
            expect: expect(f.take("expect"))?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// `None`: go on with the current row. Else start this row there.
    Play(Option<(ItemId, f64)>),
    /// With a row: only if it is the current one.
    Pause(Option<ItemId>),
    Seek(ItemId, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportRequest {
    pub session_id: String,
    pub command_id: String,
    pub action: Action,
    pub expect: Expect,
}

impl TransportRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<TransportRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "action", "item_id", "position_s", "expect"])?;
        let action = need("action", f.text("action", 1, 16)?)?;
        let (item, position) = (f.id("item_id")?, f.number("position_s", 0.0, SECONDS_MAX)?);
        let action = match (action.as_str(), item, position) {
            ("play", Some(id), p) => Action::Play(Some((id, p.unwrap_or(0.0)))),
            ("play", None, None) => Action::Play(None),
            ("play", None, Some(_)) => return Err(Refusal::invalid("`play` with `position_s` needs `item_id`")),
            ("pause", id, None) => Action::Pause(id),
            ("pause", _, Some(_)) => return Err(Refusal::invalid("`pause` takes no `position_s`")),
            ("seek", Some(id), Some(p)) => Action::Seek(id, p),
            ("seek", _, _) => return Err(Refusal::invalid("`seek` needs `item_id` and `position_s`")),
            _ => return Err(Refusal::invalid("`action` must be play, pause or seek")),
        };
        Ok(TransportRequest { session_id: need("session_id", f.session()?)?, command_id: need("command_id", f.command()?)?, action, expect: expect(f.take("expect"))? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveOutputRequest {
    pub session_id: String,
    pub command_id: String,
    pub output_id: Id,
}

impl ActiveOutputRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<ActiveOutputRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "output_id"])?;
        Ok(ActiveOutputRequest { session_id: need("session_id", f.session()?)?, command_id: need("command_id", f.command()?)?, output_id: need("output_id", f.id("output_id")?)? })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VolumeRequest {
    pub session_id: Option<String>,
    pub command_id: Option<String>,
    pub level_db: f64,
    pub from_db: Option<f64>,
    pub allow_large_step: bool,
}

impl VolumeRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<VolumeRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "level_db", "from_db", "allow_large_step"])?;
        Ok(VolumeRequest {
            session_id: f.session()?,
            command_id: f.command()?,
            level_db: need("level_db", f.number("level_db", -120.0, 0.0)?)?,
            from_db: f.number("from_db", -120.0, 0.0)?,
            allow_large_step: f.flag("allow_large_step")?.unwrap_or(false),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspRequest {
    pub session_id: String,
    pub command_id: String,
    pub choose: Vec<(DspKind, Id)>,
    pub when: Apply,
}

/// Kind to option id, as in a request and in the file of kept choices.
pub fn dsp_choice(v: Value) -> Parsed<Vec<(DspKind, Id)>> {
    let mut f = Fields::new(v, "`choose`", &DspKind::ALL.map(DspKind::name))?;
    let mut choice = Vec::new();
    for kind in DspKind::ALL {
        choice.extend(f.id(kind.name())?.map(|id| (kind, id)));
    }
    Ok(choice)
}

impl DspRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<DspRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "choose", "when"])?;
        let choose = dsp_choice(need("choose", f.take("choose"))?)?;
        if choose.is_empty() {
            return Err(Refusal::invalid("`choose` names nothing"));
        }
        let when = match f.text("when", 1, 16)?.as_deref() {
            None | Some("next_track") => Apply::NextTrack,
            Some("now") => Apply::Now,
            Some(_) => return Err(Refusal::invalid("`when` must be next_track or now")),
        };
        Ok(DspRequest { session_id: need("session_id", f.session()?)?, command_id: need("command_id", f.command()?)?, choose, when })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardRequest {
    pub session_id: String,
    pub command_id: String,
    pub ceiling_db: f64,
    pub generation: u64,
}

impl GuardRequest {
    pub fn parse(bytes: &[u8]) -> Parsed<GuardRequest> {
        let mut f = Fields::new(body(bytes)?, "the body", &["session_id", "command_id", "ceiling_db", "generation"])?;
        Ok(GuardRequest {
            session_id: need("session_id", f.session()?)?,
            command_id: need("command_id", f.command()?)?,
            ceiling_db: need("ceiling_db", f.number("ceiling_db", -120.0, 0.0)?)?,
            generation: need("generation", f.whole("generation", 1)?)?,
        })
    }
}
