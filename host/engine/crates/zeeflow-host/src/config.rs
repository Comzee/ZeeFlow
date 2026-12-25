// SPDX-License-Identifier: MIT
//! `host.toml`: the program's settings.
//!
//! A small part of TOML: `[section]` and `[a.b]` headers, `key = value` with a string, number, `true`, `false` or a list of
//! strings or numbers on one line, and `#` comments. **A key that is not known here is an error**, never ignored: a config that names
//! something the host would not do must not start a host that does not do it. `host.example.toml` explains every key.

use engine_control::engine::{Id, Output, OutputLimits};
use engine_core::{Changes, DsdOutput, NONE, OutputConfig};
use engine_sender::Format;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    List(Vec<Value>),
}

/// Why a config is refused. The text names the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn err<T>(msg: impl Into<String>) -> Result<T, ConfigError> {
    Err(ConfigError(msg.into()))
}

/// The text before an unquoted `#`.
fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match c {
            '\\' if in_str && !escaped => {
                escaped = true;
                continue;
            }
            '"' if !escaped => in_str = !in_str,
            '#' if !in_str => return &line[..i],
            _ => {}
        }
        escaped = false;
    }
    line
}

fn parse_string(text: &str) -> Result<(String, &str), ConfigError> {
    let mut chars = text.char_indices();
    chars.next(); // the opening quote
    let mut out = String::new();
    let mut escaped = false;
    for (i, c) in chars {
        if escaped {
            match c {
                '"' | '\\' => out.push(c),
                _ => return err(format!("unsupported escape \\{c}")),
            }
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return Ok((out, &text[i + 1..]));
        } else {
            out.push(c);
        }
    }
    err("a string is not closed")
}

fn parse_value(text: &str) -> Result<Value, ConfigError> {
    let text = text.trim();
    if text.starts_with('"') {
        let (s, rest) = parse_string(text)?;
        return if rest.trim().is_empty() { Ok(Value::Str(s)) } else { err("text after a string") };
    }
    if let Some(inner) = text.strip_prefix('[') {
        let mut rest = inner.trim_start();
        let mut items = Vec::new();
        loop {
            if let Some(after) = rest.strip_prefix(']') {
                return if after.trim().is_empty() { Ok(Value::List(items)) } else { err("text after an array") };
            }
            let after = if rest.starts_with('"') {
                let (s, after) = parse_string(rest)?;
                items.push(Value::Str(s));
                after
            } else {
                let (number, after) = rest.split_at(rest.find([',', ']']).unwrap_or(rest.len()));
                match parse_value(number)? {
                    n @ (Value::Int(_) | Value::Float(_)) => items.push(n),
                    _ => return err("an array holds strings or numbers"),
                }
                after
            };
            rest = after.trim_start();
            if let Some(after) = rest.strip_prefix(',') {
                rest = after.trim_start();
            } else if !rest.starts_with(']') {
                return err("an array's items are separated by commas");
            }
        }
    }
    match text {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }
    let digits = text.replace('_', "");
    if let Ok(i) = digits.parse::<i64>() {
        return Ok(Value::Int(i));
    }
    match digits.parse::<f64>() {
        Ok(f) if f.is_finite() && !digits.contains(['n', 'N', 'i', 'I']) => Ok(Value::Float(f)),
        _ => err(format!("cannot read the value `{text}`")),
    }
}

/// Every `section.key` of the text, in its order, each once.
pub fn parse(text: &str) -> Result<Vec<(String, Value)>, ConfigError> {
    let mut out: Vec<(String, Value)> = Vec::new();
    let mut section = String::new();
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let at = |m: String| ConfigError(format!("line {}: {m}", n + 1));
        if let Some(h) = line.strip_prefix('[') {
            let Some(name) = h.strip_suffix(']') else { return Err(at("a section header is not closed".into())) };
            let name = name.trim();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
                return Err(at(format!("section name `{name}`")));
            }
            section = name.to_string();
        } else if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) {
                return Err(at(format!("key `{key}`")));
            }
            let full = if section.is_empty() { key.to_string() } else { format!("{section}.{key}") };
            let value = parse_value(v).map_err(|e| at(format!("{full}: {}", e.0)))?;
            if out.iter().any(|(k, _)| *k == full) {
                return Err(at(format!("{full} is set twice")));
            }
            out.push((full, value));
        } else {
            return Err(at("neither a section header nor key = value".into()));
        }
    }
    Ok(out)
}

/// Where a thread runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuSpec {
    /// Wherever Linux puts it.
    Any,
    First,
    Last,
    One(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerSpec {
    Any,
    /// Those between the first and the last.
    Middle,
    List(Vec<usize>),
}

/// The pacing rates (bytes a second) the sender takes: the lowest is above the fastest stream (768 kHz stereo, 6.1 MB/s), the
/// highest is a 1 Gbit link.
const PACE: std::ops::RangeInclusive<u64> = 8_000_000..=125_000_000;

/// A target's address as the sender reads it, `zeeflow:<IPv4>:<port>` with an optional `?pace=<bytes/s>`, written plainly.
pub fn endpoint(text: &str) -> Option<String> {
    let rest = text.strip_prefix("zeeflow:")?;
    let (address, query) = rest.split_once('?').map_or((rest, None), |(a, q)| (a, Some(q)));
    let address = address.parse::<SocketAddrV4>().ok().filter(|a| a.port() != 0)?;
    let Some(query) = query else { return Some(format!("zeeflow:{address}")) };
    let digits = query.strip_prefix("pace=").filter(|d| !d.starts_with('0') && d.bytes().all(|b| b.is_ascii_digit()))?;
    let pace = digits.parse::<u64>().ok().filter(|p| PACE.contains(p))?;
    Some(format!("zeeflow:{address}?pace={pace}"))
}

/// One `[output.<id>]` section.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputSettings {
    pub id: Id,
    pub name: String,
    pub engine: OutputConfig,
    pub max_step_up_db: f32,
    /// Where level, pause, seek, stop and the like are made.
    pub changes: Changes,
    /// A play that begins or ends in the middle of a sound gets a way through the silence beside it.
    pub soft_edges: bool,
    /// A control address through which only this output can be commanded.
    pub listen: Option<SocketAddr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub name: String,
    pub start: Output,
    pub buffer_ms: u32,
    /// How the filter's output gets to a DSD rate, by its name in `dsp_dsd_rate`. `None`: the recommended way.
    pub dsd_step: Option<dsp_dsd_rate::Method>,
    /// `None`: beside the config file.
    pub state_file: Option<String>,
    /// Measures the DSP parts on this computer while nothing plays.
    pub measure: bool,
    pub listen: Vec<SocketAddr>,
    pub token: Option<String>,
    pub host_names: Vec<String>,
    pub allow: Vec<String>,
    pub ram_mib: Option<u64>,
    pub realtime: bool,
    pub lock_memory: bool,
    pub main_cpu: CpuSpec,
    pub dsp_cpus: WorkerSpec,
    pub output_cpu: CpuSpec,
    pub outputs: Vec<OutputSettings>,
    /// Name and file of each tone setup.
    pub tone: Vec<(String, String)>,
    /// For `ladder-measured`: the word length, and the measured step from word -1 to word 0, left and right.
    pub ladder: Option<(u32, [f64; 2])>,
}

/// `1-3,5` as a list of processors.
pub fn cpu_list(text: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in text.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b) = (a.trim().parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?);
        if a > b || b >= 1024 {
            return None;
        }
        out.extend(a..=b);
    }
    Some(out)
}

/// The settings not yet asked for.
struct Reader(Vec<(String, Value)>);

impl Reader {
    fn take(&mut self, key: &str) -> Option<Value> {
        let i = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(i).1)
    }
    fn needed(&mut self, key: &str) -> Result<Value, ConfigError> {
        self.take(key).ok_or_else(|| ConfigError(format!("{key} is missing")))
    }
    fn string(&mut self, key: &str, default: &str) -> Result<String, ConfigError> {
        match self.take(key) {
            None => Ok(default.to_string()),
            Some(Value::Str(s)) => Ok(s),
            Some(_) => err(format!("{key} is a text in quotes")),
        }
    }
    fn list(&mut self, key: &str) -> Result<Vec<String>, ConfigError> {
        let items = match self.take(key) {
            None => Vec::new(),
            Some(Value::List(l)) => l,
            Some(one) => vec![one],
        };
        let text = |v| match v {
            Value::Str(s) => Ok(s),
            _ => err(format!("{key} is a list of texts, such as [\"one\", \"two\"]")),
        };
        items.into_iter().map(text).collect()
    }
    fn boolean(&mut self, key: &str, default: bool) -> Result<bool, ConfigError> {
        match self.take(key) {
            None => Ok(default),
            Some(Value::Bool(b)) => Ok(b),
            Some(_) => err(format!("{key} is true or false")),
        }
    }
    fn addresses(&mut self, key: &str) -> Result<Vec<SocketAddr>, ConfigError> {
        let address = |t: String| t.parse::<SocketAddr>().ok().filter(|a| a.is_ipv4() && a.port() != 0);
        self.list(key)?.into_iter().map(|t| address(t).ok_or_else(|| ConfigError(format!("{key} is an IPv4 address and a port, such as 0.0.0.0:18800")))).collect()
    }
    fn cpu(&mut self, key: &str) -> Result<CpuSpec, ConfigError> {
        match self.take(key) {
            None => Ok(CpuSpec::Any),
            Some(Value::Str(s)) if s == "any" => Ok(CpuSpec::Any),
            Some(Value::Str(s)) if s == "first" => Ok(CpuSpec::First),
            Some(Value::Str(s)) if s == "last" => Ok(CpuSpec::Last),
            Some(Value::Int(i)) if (0..1024).contains(&i) => Ok(CpuSpec::One(i as usize)),
            Some(_) => err(format!("{key} is \"any\", \"first\", \"last\" or the number of a processor")),
        }
    }

    fn ladder(&mut self) -> Result<Option<(u32, [f64; 2])>, ConfigError> {
        let Some(given) = self.take("ladder.measured") else { return Ok(None) };
        let number = |v: &Value| match v {
            Value::Float(f) => Some(*f),
            Value::Int(i) => Some(*i as f64),
            _ => None,
        };
        let read = match &given {
            Value::List(l) => match &l[..] {
                [Value::Int(bits), left, right] => u32::try_from(*bits).ok().zip(number(left).zip(number(right))),
                _ => None,
            },
            _ => None,
        };
        let (bits, (left, right)) = read.ok_or_else(|| ConfigError(format!("ladder.measured: {LADDER}")))?;
        // The part itself knows what it can work with.
        dsp_ladder_steady::register_measured(&mut dsp_api::Registry::new(), bits, [left, right]).map_err(|e| ConfigError(format!("ladder.measured: {e}")))?;
        Ok(Some((bits, [left, right])))
    }

    fn output(&mut self, id: &str) -> Result<OutputSettings, ConfigError> {
        let key = |k: &str| format!("output.{id}.{k}");
        let whole = |v: Value, k: &str| match v {
            Value::Int(i) if (0..=i64::from(u32::MAX)).contains(&i) => Ok(i as u32),
            _ => err(format!("{} is a whole number", key(k))),
        };
        let address = self.needed(&key("address"))?;
        let address = match &address {
            Value::Str(s) => endpoint(s),
            _ => None,
        }
        .ok_or_else(|| ConfigError(format!("{} is zeeflow:<IPv4>:<port>, such as zeeflow:192.168.1.50:18900, and may end in ?pace=<bytes/s> from {} to {}", key("address"), PACE.start(), PACE.end())))?;
        let max_rate_hz = whole(self.needed(&key("max_rate_hz"))?, "max_rate_hz")?;
        let bits = whole(self.needed(&key("bits"))?, "bits")?;
        let filter = self.string(&key("filter"), NONE)?;
        let dsd = match self.string(&key("dsd"), NONE)?.as_str() {
            NONE => None,
            way @ ("native" | "dop") => Some(DsdOutput {
                wire: if way == "dop" { Format::Dop } else { Format::DsdU32 },
                highest: match self.take(&key("max_dsd")) {
                    None => 256,
                    Some(Value::Int(n @ (64 | 128 | 256 | 512 | 1024))) => n as u32,
                    Some(_) => return err(format!("{} is 64, 128, 256, 512 or 1024", key("max_dsd"))),
                },
                both_families: self.boolean(&key("dsd_48k"), true)?,
                modulator: self.string(&key("modulator"), "seven-pair")?,
                direct: self.boolean(&key("direct_dsd"), false)?,
            }),
            _ => return err(format!("{} is \"none\", \"native\" or \"dop\"", key("dsd"))),
        };
        let format = Some(self.string(&key("format"), "")?).filter(|f| !f.is_empty());
        let rate = Some(self.string(&key("rate"), "")?).filter(|r| !r.is_empty());
        let rates_hz = match self.take(&key("rates_hz")) {
            None => Vec::new(),
            Some(Value::List(l)) => l.into_iter().map(|v| whole(v, "rates_hz")).collect::<Result<_, _>>().map_err(|_| ConfigError(format!("{} is a list of rates, such as [44100, 48000, 96000]", key("rates_hz"))))?,
            Some(_) => return err(format!("{} is a list of rates, such as [44100, 48000, 96000]", key("rates_hz"))),
        };
        let start_silence_ms = self.take(&key("start_silence_ms")).map_or(Ok(0), |v| whole(v, "start_silence_ms"))?;
        let mut db = |k: &str, default: f32| match self.take(&key(k)) {
            None => Ok(default),
            Some(Value::Float(f)) => Ok(f as f32),
            Some(Value::Int(i)) => Ok(i as f32),
            Some(_) => err(format!("{} is a number of dB", key(k))),
        };
        let (min, max) = (db("volume_min_db", -60.0)?, db("volume_max_db", 0.0)?);
        let start = db("volume_start_db", (-30f32).clamp(min.min(max), max))?;
        let limits = OutputLimits::new(min, max, start)
            .ok_or_else(|| ConfigError(format!("output.{id}: -120 <= volume_min_db <= volume_start_db <= volume_max_db <= 0 must hold; it is {min}, {start}, {max}")))?;
        let max_step_up_db = db("max_step_up_db", 6.0)?;
        let pcm_trim_db = db("pcm_trim_db", 0.0)?;
        if !(max_step_up_db > 0.0) {
            return err(format!("{} must be above 0", key("max_step_up_db")));
        }
        let changes = self.string(&key("changes"), Changes::default().name())?;
        let changes = Changes::of(&changes).ok_or_else(|| ConfigError(format!("{} is \"{}\"", key("changes"), Changes::ALL.map(Changes::name).join("\" or \""))))?;
        Ok(OutputSettings {
            id: Id::new(id).ok_or_else(|| ConfigError(format!("the output name `{id}`: 1 to 64 letters, digits, _ or -")))?,
            name: self.string(&key("name"), id)?,
            max_step_up_db,
            changes,
            soft_edges: self.boolean(&key("soft_edges"), false)?,
            listen: match self.addresses(&key("listen"))?[..] {
                [] => None,
                [one] => Some(one),
                _ => return err(format!("{} is one address", key("listen"))),
            },
            engine: OutputConfig {
                id: id.into(),
                endpoint: address,
                max_rate_hz,
                rates_hz,
                rate,
                bits,
                filter_hires: self.string(&key("filter_hires"), &filter)?,
                filter,
                dither: self.string(&key("dither"), NONE)?,
                processes: self.list(&key("processes"))?,
                source_processes: self.list(&key("source_processes"))?,
                limits,
                preload: self.boolean(&key("preload"), false)?,
                dsd,
                dop_input: self.boolean(&key("dop_input"), false)?,
                dsd_to_pcm: self.string(&key("dsd_to_pcm"), engine_core::DSD_TO_PCM)?,
                dsd_to_dsd: self.string(&key("dsd_to_dsd"), engine_core::DSD_TO_DSD)?,
                format,
                pcm_trim_db,
                start_silence_ms,
                quick_pause: self.boolean(&key("quick_pause"), false)?,
            },
        })
    }
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, ConfigError> {
        let mut r = Reader(parse(text)?);
        let mut ids: Vec<String> = Vec::new();
        for (k, _) in &r.0 {
            if let Some((id, _)) = k.strip_prefix("output.").and_then(|k| k.rsplit_once('.')) {
                if id.contains('.') {
                    return err(format!("the output name `{id}`: no dots"));
                }
                if !ids.iter().any(|i| i == id) {
                    ids.push(id.into());
                }
            }
        }
        if ids.is_empty() {
            return err("there is no output: a section [output.<name>] with address, max_rate_hz and bits is needed");
        }
        let outputs = ids.iter().map(|id| r.output(id)).collect::<Result<Vec<_>, _>>()?;
        if let Some((i, o)) = outputs.iter().enumerate().find(|(i, o)| outputs[..*i].iter().any(|p| p.engine.endpoint == o.engine.endpoint)) {
            return err(format!("output.{} has the address of another output ({i} before it): a target plays one stream", o.id));
        }
        let start = r.string("host.start_output", &ids[0])?;
        let start = ids.iter().position(|i| *i == start).ok_or_else(|| ConfigError(format!("host.start_output: there is no output `{start}`")))?;

        let mut listen = r.addresses("control.listen")?;
        if listen.is_empty() {
            listen.push(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), engine_control::server::PORT));
        }
        let token = match r.string("control.token", "")? {
            t if t.is_empty() => None,
            t => Some(t),
        };
        let open = listen.iter().chain(outputs.iter().filter_map(|o| o.listen.as_ref())).find(|a| !a.ip().is_loopback());
        if let (Some(a), None) = (open, &token) {
            return err(format!("control.token is missing: {a} can be reached from other machines. Make one with: openssl rand -hex 16"));
        }
        let allow = r.list("source.allow")?;
        if allow.is_empty() {
            return err("source.allow is missing: the addresses tracks may come from, such as [\"http://192.168.1.10:8878\"]");
        }
        let names: Vec<String> = r.0.iter().filter_map(|(k, _)| k.strip_prefix("tone.").map(String::from)).collect();
        let tone = names.into_iter().map(|n| Ok((r.string(&format!("tone.{n}"), "")?, n))).map(|x| x.map(|(file, n)| (n, file))).collect::<Result<Vec<_>, ConfigError>>()?;
        let ladder = r.ladder()?;
        for o in outputs.iter().filter(|o| o.engine.dither == dsp_ladder_steady::MEASURED) {
            match ladder {
                None => return err(format!("output.{}.dither is \"{}\", which needs the steps you measured at this DAC: {LADDER}. Not measured? Take \"ladder-quiet\"", o.id, dsp_ladder_steady::MEASURED)),
                Some((bits, _)) if bits != o.engine.bits => return err(format!("ladder.measured was measured with {bits} bits, but output.{} sends {}: they must be the same", o.id, o.engine.bits)),
                Some(_) => {}
            }
        }
        let settings = Settings {
            tone,
            ladder,
            name: r.string("host.name", "ZeeFlow host")?,
            start: Output(u8::try_from(start).map_err(|_| ConfigError("too many outputs".into()))?),
            buffer_ms: match r.take("host.buffer_ms") {
                None => 400,
                Some(Value::Int(i)) if (100..=500).contains(&i) => i as u32,
                Some(_) => return err("host.buffer_ms is 100 to 500"),
            },
            measure: r.boolean("host.measure", true)?,
            dsd_step: match r.string("host.dsd_step", "")? {
                n if n.is_empty() => None,
                n => {
                    let ways = dsp_dsd_rate::options();
                    let known = || ways.iter().map(|w| w.0).collect::<Vec<_>>().join("\" or \"");
                    Some(ways.iter().find(|w| w.0 == n).map(|w| w.1).ok_or_else(|| ConfigError(format!("host.dsd_step is \"{}\"", known())))?)
                }
            },
            state_file: match r.string("host.state_file", "")? {
                f if f.is_empty() => None,
                f => Some(f),
            },
            listen,
            token,
            host_names: r.list("control.host_names")?,
            allow,
            ram_mib: match r.take("source.ram_mib") {
                None => None,
                Some(Value::Int(i)) if (64..=1 << 20).contains(&i) => Some(i as u64),
                Some(_) => return err("source.ram_mib is a whole number of MiB, 64 or more"),
            },
            realtime: r.boolean("threads.realtime", false)?,
            lock_memory: r.boolean("threads.lock_memory", false)?,
            main_cpu: r.cpu("threads.main_cpu")?,
            output_cpu: r.cpu("threads.output_cpu")?,
            dsp_cpus: match r.take("threads.dsp_cpus") {
                None => WorkerSpec::Any,
                Some(Value::Str(s)) if s == "any" => WorkerSpec::Any,
                Some(Value::Str(s)) if s == "middle" => WorkerSpec::Middle,
                Some(Value::Str(s)) => WorkerSpec::List(cpu_list(&s).filter(|l| l.len() <= 2).ok_or_else(|| ConfigError(DSP_CPUS.into()))?),
                Some(Value::Int(i)) if (0..1024).contains(&i) => WorkerSpec::List(vec![i as usize]),
                Some(_) => return err(DSP_CPUS),
            },
            outputs,
        };
        match r.0.first() {
            Some((extra, _)) => err(format!("{extra} is not a setting of this program")),
            None => Ok(settings),
        }
    }
}

const LADDER: &str = "a section [ladder] with measured = [bits, left, right], such as [18, 1.23, 1.16] (docs/dsp/ladder-steady.md)";
const DSP_CPUS: &str = "threads.dsp_cpus is \"any\", \"middle\" or one or two processors such as \"1-2\"";

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: &str = "[source]\nallow = [\"http://192.168.1.10:8878\"]\n[output.dac]\naddress = \"zeeflow:192.168.1.50:18900\"\nmax_rate_hz = 192000\nbits = 24\n";

    fn ok(text: &str) -> Settings {
        Settings::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }
    #[track_caller]
    fn bad(text: &str, why: &str) {
        match Settings::parse(text) {
            Ok(_) => panic!("accepted: {text}"),
            Err(e) => assert!(e.0.contains(why), "{text}: `{e}` does not say `{why}`"),
        }
    }

    #[test]
    fn the_shortest_config_is_careful() {
        let s = ok(MIN);
        assert_eq!(s.listen, ["127.0.0.1:18800".parse().unwrap()]);
        assert_eq!((s.realtime, s.lock_memory, s.main_cpu, s.dsp_cpus, s.output_cpu), (false, false, CpuSpec::Any, WorkerSpec::Any, CpuSpec::Any));
        let o = &s.outputs[0].engine;
        assert_eq!(ok(&format!("{MIN}[tone]\nmy-room = \"room.tone\"")).tone, [("my-room".to_string(), "room.tone".to_string())]);
        assert_eq!(ok(&format!("{MIN}filter = \"x\"")).outputs[0].engine.filter_hires, "x", "one filter for all music unless another is named");
        assert_eq!((o.filter.as_str(), o.dither.as_str(), o.processes.len(), o.preload), ("none", "none", 0, false));
        assert_eq!((o.rates_hz.len(), &o.rate, o.pcm_trim_db, o.start_silence_ms, o.quick_pause), (0, &None, 0.0, 0, false));
        assert_eq!((o.limits.min_db(), o.limits.start_db(), o.limits.max_db()), (-60.0, -30.0, 0.0));
        assert_eq!(s.outputs[0].changes, Changes::BehindBuffer, "as before, unless asked");
        assert!(!s.outputs[0].soft_edges && ok(&format!("{MIN}soft_edges = true")).outputs[0].soft_edges);
        for changes in Changes::ALL {
            assert_eq!(ok(&format!("{MIN}changes = \"{}\"", changes.name())).outputs[0].changes, changes);
        }
    }

    #[test]
    fn the_examples_are_accepted_and_the_engine_takes_them() {
        let vm = include_str!("../vm.example.toml");
        bad(vm, "control.token is missing");
        for text in [include_str!("../host.example.toml"), &vm.replace("token = \"\"", "token = \"0123456789abcdef0123456789abcdef\"")] {
            let s = ok(text);
            let allow: Vec<&str> = s.allow.iter().map(String::as_str).collect();
            let config = engine_core::Config {
                outputs: s.outputs.iter().map(|o| o.engine.clone()).collect(),
                registry: crate::parts(),
                loader: engine_loader::Config::new(&allow).unwrap(),
                realtime: false,
                output_cpu: None,
                event_cpu: None,
                two_threads: true,
                buffer_ms: s.buffer_ms,
            };
            engine_core::CoreEngine::new(config, engine_sender::Sender::new().unwrap()).unwrap();
        }
    }

    /// The clean-up filters have nothing to do in a CD, and the repairs want the samples of the file.
    #[test]
    fn repairs_and_clean_up_have_their_places() {
        let takes = |lines: &str| {
            let s = ok(&format!("{MIN}{lines}"));
            let config = engine_core::Config {
                outputs: s.outputs.iter().map(|o| o.engine.clone()).collect(),
                registry: crate::parts(),
                loader: engine_loader::Config::new(&["http://192.168.1.10:8878"]).unwrap(),
                realtime: false,
                output_cpu: None,
                event_cpu: None,
                two_threads: true,
                buffer_ms: s.buffer_ms,
            };
            engine_core::CoreEngine::new(config, engine_sender::Sender::new().unwrap()).map(|_| ())
        };
        takes("source_processes = [\"declip\", \"edge-repair\", \"soft30\", \"band8x\"]\nprocesses = [\"edge20-linear\", \"limiter-patient\"]").unwrap();
        for repair in ["declip", "declip-adaptive", "declip-adaptive-half", "rebuild-peaks"] {
            takes(&format!("source_processes = [\"{repair}\"]")).unwrap();
            assert!(takes(&format!("processes = [\"{repair}\"]")).unwrap_err().contains("source_processes"));
        }
        assert!(takes("dop_input = true\ndsd_to_pcm = \"matched\"").unwrap_err().contains("dsd-matched, dsd-matched-6db"));
    }

    fn engine_of(s: &Settings) -> engine_core::CoreEngine {
        let config = engine_core::Config {
            outputs: s.outputs.iter().map(|o| o.engine.clone()).collect(),
            registry: crate::parts(),
            loader: engine_loader::Config::new(&["http://192.168.1.10:8878"]).unwrap(),
            realtime: false,
            output_cpu: None,
            event_cpu: None,
            two_threads: true,
            buffer_ms: s.buffer_ms,
        };
        engine_core::CoreEngine::new(config, engine_sender::Sender::new().unwrap()).unwrap()
    }

    /// `round` and `tpdf` are gone from the list: `rounding` and `triangular` do the same in less time. An old config or saved choice still holds them.
    #[test]
    fn old_names_of_dithers_mean_the_new_parts() {
        use engine_control::engine::{Apply, DspKind, Engine, EngineError, Id, Output};
        let file = std::env::temp_dir().join(format!("zeeflow-old-names-{}", std::process::id()));
        for (old, new, other, other_new) in [("round", "rounding", "tpdf", "triangular"), ("tpdf", "triangular", "round", "rounding")] {
            let make = || engine_of(&ok(&format!("{MIN}dither = \"{old}\"")));
            let mut engine = make();
            let shaper = |e: &engine_core::CoreEngine| e.dsp(Output(0)).chosen.iter().find(|c| c.0 == DspKind::Shaper).unwrap().1;
            assert_eq!(shaper(&engine).as_str(), new);
            engine.set_dsp(Output(0), &[(DspKind::Shaper, Id::new("bell").unwrap())], Apply::Now).unwrap();
            assert_eq!(shaper(&engine).as_str(), "bell");
            engine.set_dsp(Output(0), &[(DspKind::Shaper, Id::new(old).unwrap())], Apply::Now).unwrap();
            assert_eq!(shaper(&engine).as_str(), new);
            let list = engine.dsp_options(Output(0));
            let list = &list.iter().find(|l| l.0 == DspKind::Shaper).unwrap().1;
            assert!(list.iter().any(|o| o.id.as_str() == new) && list.iter().all(|o| o.id.as_str() != old));
            // A file from before, with the same configuration: the choice in it still holds.
            let id = Id::new("dac").unwrap();
            std::fs::write(&file, format!("{{\"{id}\":{{\"default\":{{\"shaper\":\"{old}\"}},\"chosen\":{{\"shaper\":\"{other}\"}}}}}}")).unwrap();
            let mut engine = make();
            engine_control::keep::Keep::restore(file.clone(), &[id], &mut engine);
            assert_eq!(shaper(&engine).as_str(), other_new);
            // One that needs a setting says so.
            let refused = engine.set_dsp(Output(0), &[(DspKind::Shaper, Id::new("ladder-measured").unwrap())], Apply::Now);
            assert!(matches!(refused, Err(EngineError::OptionRefused(why)) if why.contains("[ladder] measured")));
        }
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn what_a_dac_needs() {
        let o = ok(&format!(
            "{MIN}rates_hz = [44_100, 48000,96000 ,192000]\nrate = \"as-needed\"\ndsd = \"dop\"\ndsd_48k = false\npcm_trim_db = -3.5\nstart_silence_ms = 1000\nquick_pause = true"
        ));
        let o = &o.outputs[0].engine;
        assert_eq!((&o.rates_hz[..], o.rate.as_deref()), (&[44_100, 48_000, 96_000, 192_000][..], Some("as-needed")));
        assert_eq!((o.dsd.as_ref().map(|d| d.both_families), o.pcm_trim_db, o.start_silence_ms, o.quick_pause), (Some(false), -3.5, 1000, true));
        assert_eq!((o.source_processes.len(), o.dop_input, o.dsd.as_ref().map(|d| d.direct)), (0, false, Some(false)), "nothing of this without being asked");
    }

    #[test]
    fn corrections_ahead_of_the_filter_and_dsd_inside_flac() {
        let o = ok(&format!("{MIN}source_processes = [\"room\", \"head\"]\nprocesses = [\"limiter\"]\ndop_input = true\ndsd = \"native\"\ndirect_dsd = true\nformat = \"follow\""));
        let o = &o.outputs[0].engine;
        assert_eq!((&o.source_processes[..], &o.processes[..]), (&["room".to_string(), "head".to_string()][..], &["limiter".to_string()][..]));
        assert_eq!((o.dop_input, o.dsd.as_ref().map(|d| d.direct), o.format.as_deref()), (true, Some(true), Some("follow")));
        assert!(ok(&format!("{MIN}dop_input = true")).outputs[0].engine.dop_input, "for a DAC that takes PCM only");
    }

    #[test]
    fn the_filters_for_dsd() {
        let s = ok(MIN);
        let o = &s.outputs[0].engine;
        assert_eq!((s.dsd_step, o.dsd_to_pcm.as_str(), o.dsd_to_dsd.as_str()), (None, "dsd-matched", "dsd-dsd-matched"));
        let s = ok(&format!("{MIN}dsd_to_pcm = \"dsd-wall\"\ndsd_to_dsd = \"dsd-dsd-gentle-wide\"\n[host]\ndsd_step = \"polynomial\""));
        let o = &s.outputs[0].engine;
        assert_eq!((s.dsd_step, o.dsd_to_pcm.as_str(), o.dsd_to_dsd.as_str()), (Some(dsp_dsd_rate::Method::Polynomial), "dsd-wall", "dsd-dsd-gentle-wide"));
        bad(&format!("{MIN}[host]\ndsd_step = \"comb\""), "\"spread-comb\" or \"polynomial\"");
    }

    /// Without the owner's own measurement, or with one that cannot be right, `ladder-measured` does not play.
    #[test]
    fn a_measured_ladder_needs_its_measurement() {
        let with = |line: &str| format!("{}dither = \"ladder-measured\"\n{line}", MIN.replace("bits = 24", "bits = 18"));
        assert_eq!(ok(MIN).ladder, None);
        assert_eq!(ok(&with("[ladder]\nmeasured = [18, 1.23, 1]")).ladder, Some((18, [1.23, 1.0])));
        for (line, why) in [
            ("", "needs the steps you measured"),
            ("[ladder]\nmeasured = [16, 1.23, 1.16]", "measured with 16 bits, but output.dac sends 18"),
            ("[ladder]\nmeasured = [18, 1.23]", "[bits, left, right]"),
            ("[ladder]\nmeasured = 1.23", "[bits, left, right]"),
            ("[ladder]\nmeasured = [18, \"a\", 1]", "[bits, left, right]"),
            ("[ladder]\nmeasured = [-18, 1, 1]", "[bits, left, right]"),
            ("[ladder]\nmeasured = [18, 1.0, 1.51]", "from 0.5 to 1.5, not 1.51"),
            ("[ladder]\nmeasured = [18, 0.49, 1.0]", "not 0.49"),
            ("[ladder]\nmeasured = [24, 1.0, 1.0]", "16 to 20 bits, not 24"),
            ("[ladder]\nmy-dac = [18, 1.0, 1.0]", "needs the steps you measured"),
        ] {
            bad(&with(line), why);
        }
        bad(&format!("{MIN}[ladder]\nmy-dac = [18, 1.0, 1.0]"), "ladder.my-dac is not a setting");
    }

    #[test]
    fn outputs_keep_their_order() {
        let two = format!("{MIN}[output.a]\naddress = \"zeeflow:192.168.1.51:018900?pace=25000000\"\nmax_rate_hz = 768_000\nbits = 32\nvolume_max_db = -40.5\n[host]\nstart_output = \"a\"\n");
        let s = ok(&two);
        assert_eq!(s.outputs.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["dac", "a"]);
        assert_eq!((s.start, s.outputs[1].engine.endpoint.as_str()), (Output(1), "zeeflow:192.168.1.51:18900?pace=25000000"));
        // The default start level never lies above the ceiling.
        assert_eq!(s.outputs[1].engine.limits.start_db(), -40.5);
    }

    #[test]
    fn refuses_what_it_does_not_know_or_cannot_read() {
        bad("", "no output");
        for (line, why) in [
            ("shaper = \"x\"", "output.dac.shaper is not a setting"),
            ("bits = 32", "set twice"),
            ("volume_start_db = 3", "must hold"),
            ("volume_max_db = 0.5", "must hold"),
            ("volume_min_db = nan", "cannot read"),
            ("max_step_up_db = 0", "above 0"),
            ("preload = 1", "true or false"),
            ("name = \"open", "not closed"),
            ("garbage", "line 7"),
            ("[tone]\nx = 1", "tone.x is a text"),
            ("dsd = \"yes\"", "\"native\" or \"dop\""),
            ("max_dsd = 256", "output.dac.max_dsd is not a setting"),
            ("dsd_48k = false", "output.dac.dsd_48k is not a setting"),
            ("direct_dsd = true", "output.dac.direct_dsd is not a setting"),
            ("dsd = \"dop\"\ndirect_dsd = 1", "true or false"),
            ("dop_input = \"yes\"", "true or false"),
            ("source_processes = [1]", "a list of texts"),
            ("rates_hz = 96000", "a list of rates"),
            ("rates_hz = [\"96000\"]", "a list of rates"),
            ("rates_hz = [96000", "separated by commas"),
            ("rates_hz = [true]", "strings or numbers"),
            ("processes = [1]", "a list of texts"),
            ("start_silence_ms = 0.5", "a whole number"),
            ("changes = \"quick\"", "\"in-buffer\" or \"behind-buffer\""),
            ("changes = true", "a text"),
            ("soft_edges = 1", "true or false"),
            ("pcm_trim_db = \"-3\"", "a number of dB"),
            ("dsd = \"dop\"\nmax_dsd = 100", "64, 128"),
            ("[threads]\ndsp_cpus = \"1-3\"", "threads.dsp_cpus"),
            ("[threads]\noutput_cpu = \"x\"", "threads.output_cpu"),
            ("[threads]\nworker = 1", "threads.worker is not a setting"),
            ("[control]\nlisten = \"[::]:18800\"", "IPv4"),
            ("[control]\nlisten = \"0.0.0.0:18800\"", "control.token is missing"),
            ("listen = \"192.168.1.5:18801\"", "control.token is missing"),
            ("[host]\nbuffer_ms = 50", "100 to 500"),
            ("[host]\nstart_output = \"both\"", "no output `both`"),
            ("[source]\nram_mib = 1", "64 or more"),
            ("[output.b]\nbits = 24", "output.b.address is missing"),
            ("[output.b]\naddress = \"zeeflow:192.168.1.50:18900\"\nmax_rate_hz = 96000\nbits = 24", "address of another output"),
        ] {
            bad(&format!("{MIN}{line}\n"), why);
        }
        bad(&MIN.replace("allow", "allowed"), "source.allow is missing");
        bad(&MIN.replace("max_rate_hz = 192000\n", ""), "output.dac.max_rate_hz is missing");
    }

    #[test]
    fn addresses_of_targets() {
        for wrong in ["", "192.168.1.50:18900", "zeeflow:192.168.1.50", "zeeflow:192.168.1.50:0", "zeeflow:pi.local:18900", "zeeflow:[::1]:18900"] {
            assert_eq!(endpoint(wrong), None, "{wrong}");
        }
        for pace in ["7999999", "125000001", "08000000", "", "-1", "1e7", "25000000&x=1"] {
            assert_eq!(endpoint(&format!("zeeflow:192.168.1.50:18900?pace={pace}")), None, "{pace}");
        }
    }
}
