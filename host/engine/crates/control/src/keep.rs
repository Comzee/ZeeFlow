// SPDX-License-Identifier: MIT
//! The file that keeps the DSP choices over a restart. Levels are not in it, on purpose: every start begins at the start levels.
//!
//! Beside each choice it holds the default the configuration had at that time. When somebody changes the configuration afterwards, that is the
//! newer wish, and the choice is dropped.

use crate::engine::{Apply, DspKind, Engine, Id, Output};
use crate::json::{self, Value};
use crate::request::dsp_choice;
use std::io::{self, Read, Write};
use std::path::PathBuf;

type Choice = Vec<(DspKind, Id)>;

/// Longest file read: 64 outputs fit many times.
const FILE_MAX: u64 = 256 * 1024;

pub struct Keep {
    path: PathBuf,
    /// Per output: its id and what the configuration gives it.
    defaults: Vec<(Id, Choice)>,
    written: String,
}

fn field(v: Value, name: &str) -> Option<Value> {
    match v {
        Value::Obj(f) => f.into_iter().find(|(n, _)| n == name).map(|(_, v)| v),
        _ => None,
    }
}

pub fn choice_json(c: &[(DspKind, Id)]) -> String {
    let fields: Vec<String> = c.iter().map(|(k, id)| format!("\"{}\":\"{id}\"", k.name())).collect();
    format!("{{{}}}", fields.join(","))
}

impl Keep {
    /// Reads the file and gives the engine what still holds. A file that is missing or damaged is no choice; an option that is gone or
    /// refused leaves the default. Must run before anything was chosen.
    pub fn restore(path: PathBuf, outputs: &[Id], engine: &mut dyn Engine) -> Keep {
        let defaults: Vec<(Id, Choice)> = outputs.iter().enumerate().map(|(i, id)| (*id, engine.dsp(Output(i as u8)).chosen)).collect();
        let mut text = Vec::new();
        let read = std::fs::File::open(&path).and_then(|f| f.take(FILE_MAX).read_to_end(&mut text));
        let file = read.ok().and_then(|_| json::parse(&text).ok());
        for (i, (id, default)) in defaults.iter().enumerate() {
            let Some(entry) = file.clone().and_then(|f| field(f, id.as_str())) else { continue };
            let part = |name| -> Choice {
                let kept = field(entry.clone(), name).and_then(|v| dsp_choice(v).ok()).unwrap_or_default();
                kept.into_iter().map(|(k, id)| (k, engine.dsp_today(k, id))).collect()
            };
            let (was, chosen) = (part("default"), part("chosen"));
            let holds = |k: DspKind| default.iter().find(|d| d.0 == k).is_some_and(|d| was.contains(d));
            let wanted: Choice = chosen.into_iter().filter(|c| holds(c.0) && !default.contains(c)).collect();
            let output = Output(i as u8);
            if !wanted.is_empty() && engine.set_dsp(output, &wanted, Apply::NextTrack).is_err() {
                // One of them is gone: the others may still hold.
                for one in wanted {
                    let _ = engine.set_dsp(output, &[one], Apply::NextTrack);
                }
            }
        }
        Keep { path, defaults, written: String::new() }
    }

    /// Writes the present choices, whole or not at all: a power cut leaves the old file or the new one.
    pub fn save(&mut self, chosen: &[Choice]) -> io::Result<()> {
        let entries: Vec<String> =
            self.defaults.iter().zip(chosen).map(|((id, default), chosen)| format!("\"{id}\":{{\"default\":{},\"chosen\":{}}}", choice_json(default), choice_json(chosen))).collect();
        let text = format!("{{{}}}\n", entries.join(",\n"));
        if text == self.written {
            return Ok(());
        }
        let mut new = self.path.clone().into_os_string();
        new.push(".new");
        let mut f = std::fs::File::create(&new)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&new, &self.path)?;
        self.written = text;
        Ok(())
    }
}
