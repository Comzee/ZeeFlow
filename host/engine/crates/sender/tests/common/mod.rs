// SPDX-License-Identifier: MIT
//! Shared by the test programs: sources, listeners and a fake sender.
#![allow(dead_code)]

use engine_sender::fake::FakeOptions;
use engine_sender::{Event, Listener, OutputOptions, Pull, Sender, Source};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SEC: u64 = 1_000_000_000;
pub const MS: u64 = 1_000_000;

/// Two receivers. Nothing connects to them: the fake records the open.
pub const A: &str = "zeeflow:127.0.0.1:18900";
pub const B: &str = "zeeflow:127.0.0.1:18901?pace=8000000";

/// The tests' options (the fake has no use for a priority).
pub const PLAIN: OutputOptions = OutputOptions { realtime: false, stream_cpu: None, event_cpu: None };

/// Deterministic bytes, remembering every block it handed out and every hint.
pub struct PatternSource {
    buf: Vec<u8>,
    calls: u64,
    history: Arc<Mutex<Vec<u8>>>,
    hints: Arc<Mutex<Vec<usize>>>,
}

impl PatternSource {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> (PatternSource, Arc<Mutex<Vec<u8>>>, Arc<Mutex<Vec<usize>>>) {
        let history = Arc::new(Mutex::new(Vec::new()));
        let hints = Arc::new(Mutex::new(Vec::new()));
        (PatternSource { buf: Vec::new(), calls: 0, history: history.clone(), hints: hints.clone() }, history, hints)
    }
}

impl Source for PatternSource {
    fn pull(&mut self, hint: usize) -> Pull<'_> {
        self.buf.resize(hint, 0);
        for (i, b) in self.buf.iter_mut().enumerate() {
            *b = (self.calls as u8).wrapping_mul(7).wrapping_add(i as u8);
        }
        self.calls += 1;
        self.history.lock().unwrap().extend_from_slice(&self.buf);
        self.hints.lock().unwrap().push(hint);
        Pull::Block(&self.buf)
    }
}

/// A source that answers with as many bytes as the closure makes of the hint (`None` ends the stream).
pub struct FnSource<F: FnMut(usize) -> Option<usize> + Send + 'static>(pub F, Vec<u8>);

impl<F: FnMut(usize) -> Option<usize> + Send + 'static> FnSource<F> {
    pub fn new(f: F) -> Self {
        FnSource(f, vec![0u8; 1 << 20])
    }
}

impl<F: FnMut(usize) -> Option<usize> + Send + 'static> Source for FnSource<F> {
    fn pull(&mut self, hint: usize) -> Pull<'_> {
        match (self.0)(hint) {
            Some(n) => Pull::Block(&self.1[..n]),
            None => Pull::End,
        }
    }
}

/// Silence for as long as it is asked.
pub fn silence() -> impl Source {
    FnSource::new(Some)
}

#[derive(Clone, Default)]
pub struct EventLog(pub Arc<Mutex<Vec<Event>>>);

impl EventLog {
    pub fn events(&self) -> Vec<Event> {
        self.0.lock().unwrap().clone()
    }
}

impl Listener for EventLog {
    fn event(&mut self, event: Event) {
        self.0.lock().unwrap().push(event);
    }
}

/// Counts events without allocating.
#[derive(Clone, Default)]
pub struct EventCounter(pub Arc<AtomicU64>);

impl Listener for EventCounter {
    fn event(&mut self, _event: Event) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// A sender on the recording fake with a manual clock.
pub fn fake_sender() -> Sender {
    Sender::new_fake(&FakeOptions { capture_bytes: 1 << 20, ..FakeOptions::manual() }).expect("a sender")
}

pub fn until(what: &str, mut cond: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !cond() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::yield_now();
    }
}
