// SPDX-License-Identifier: MIT
//! The bench of the tests: the engine as the host program builds it, on the recording fake sender with a clock moved by
//! hand, and FLAC files served on 127.0.0.1. Nothing plays, and what a test sees does not depend on the machine's speed.
#![allow(dead_code)]

#[path = "../../../loader/tests/common/flac.rs"]
pub mod flac;
#[path = "../../../loader/tests/common/server.rs"]
pub mod server;

use dsp_api::{About, Cost, Kind, LinkedProcess, Modulator, Process, Registry, Resampler};
use dsp_level::limiter::{LimiterSettings, LinkedLimiter};
use engine_control::engine::*;
use engine_core::{Config, CoreEngine, OutputConfig};
use engine_sender::Sender;
pub use engine_sender::fake::FakeOptions;
use flac::{Spec, encode};
pub use server::*;
use std::sync::Arc;
use std::time::Duration;

pub const PATIENCE: Duration = Duration::from_secs(60);
const STEP_MS: u64 = 50;

/// Two outputs: `plain` leaves the samples alone, `full` uses everything there is.
pub const PLAIN: Output = Output(0);
pub const FULL: Output = Output(1);

pub fn outputs() -> Vec<OutputConfig> {
    let plain = OutputConfig {
        id: "plain".into(),
        endpoint: "zeeflow:127.0.0.1:18900".into(),
        max_rate_hz: 96_000,
        rates_hz: vec![],
        rate: None,
        bits: 32,
        filter: "none".into(),
        filter_hires: "none".into(),
        dither: "none".into(),
        processes: vec![],
        source_processes: vec![],
        dsd: None,
        dop_input: false,
        dsd_to_pcm: engine_core::DSD_TO_PCM.into(),
        dsd_to_dsd: engine_core::DSD_TO_DSD.into(),
        format: None,
        limits: OutputLimits::new(-60.0, 0.0, 0.0).unwrap(),
        preload: false,
        pcm_trim_db: 0.0,
        start_silence_ms: 0,
        quick_pause: false,
    };
    let full = OutputConfig {
        id: "full".into(),
        endpoint: "zeeflow:127.0.0.1:18901".into(),
        max_rate_hz: 384_000,
        rates_hz: vec![],
        rate: None,
        bits: 24,
        filter: "kaiser".into(),
        filter_hires: "kaiser".into(),
        dither: "shaped".into(),
        processes: vec!["limiter".into()],
        source_processes: vec![],
        dsd: None,
        dop_input: false,
        dsd_to_pcm: engine_core::DSD_TO_PCM.into(),
        dsd_to_dsd: engine_core::DSD_TO_DSD.into(),
        format: None,
        limits: OutputLimits::new(-60.0, -3.0, -20.0).unwrap(),
        preload: false,
        pcm_trim_db: 0.0,
        start_silence_ms: 0,
        quick_pause: false,
    };
    vec![plain, full]
}

/// The run is one with changes in what waits (`ZF_CHANGES=in-buffer`): what is said of the fades behind the buffer does not hold there; `tests/quiet.rs` has it.
pub fn in_buffer() -> bool {
    std::env::var("ZF_CHANGES").is_ok_and(|n| n == engine_core::Changes::InBuffer.name())
}

pub fn id(s: &str) -> ItemId {
    Id::new(s).unwrap()
}

/// A part with a mistake in it: it panics after so many samples.
struct Faulty(usize);

impl Process for Faulty {
    fn process(&mut self, block: &mut [f64]) {
        self.0 = self.0.checked_sub(block.len()).expect("this part is broken, as the test wants");
    }
    fn reset(&mut self) {}
}

/// Straight lines between the samples, at any ratio: no sound worth hearing, but every length and place is easy to know.
struct Between {
    step: f64,
    place: f64,
    /// Samples taken, and the last one.
    taken: f64,
    last: f64,
}

impl Resampler for Between {
    fn process(&mut self, input: &[f64], output: &mut Vec<f64>) {
        for x in input {
            // The new sample lies at `taken`, the last one a step before it.
            while self.place * self.step <= self.taken {
                let ahead = self.taken - self.place * self.step;
                output.push(x + (self.last - x) * ahead);
                self.place += 1.0;
            }
            (self.last, self.taken) = (*x, self.taken + 1.0);
        }
    }
    fn flush(&mut self, output: &mut Vec<f64>) {
        self.process(&[0.0], output);
    }
    fn reset(&mut self) {
        (self.place, self.taken, self.last) = (0.0, 0.0, 0.0);
    }
    fn max_output(&self, input_len: usize) -> usize {
        (input_len as f64 / self.step) as usize + 2
    }
    fn delay(&self) -> f64 {
        0.0
    }
}

/// Far too loud.
struct FourTimes;
impl Process for FourTimes {
    fn process(&mut self, block: &mut [f64]) {
        block.iter_mut().for_each(|x| *x *= 4.0);
    }
    fn reset(&mut self) {}
}

/// Takes half of it away, or spoils a sample now and then.
struct Half;

/// Only holds the music back, and calls that its delay, or keeps it to itself like a pipe that is late on purpose.
struct Holds(std::collections::VecDeque<f64>, bool);

impl Process for Holds {
    fn process(&mut self, block: &mut [f64]) {
        for x in block {
            self.0.push_back(*x);
            *x = self.0.pop_front().unwrap();
        }
    }
    fn reset(&mut self) {
        self.0.iter_mut().for_each(|x| *x = 0.0);
    }
    fn delay(&self) -> usize {
        if self.1 { self.0.len() } else { 0 }
    }
    fn holds(&self) -> usize {
        self.0.len()
    }
}

impl Process for Half {
    fn process(&mut self, block: &mut [f64]) {
        block.iter_mut().for_each(|x| *x *= 0.5);
    }
    fn reset(&mut self) {}
}

/// Cuts off what is louder than 0.3.
struct Rough;

impl Process for Rough {
    fn process(&mut self, block: &mut [f64]) {
        block.iter_mut().for_each(|x| *x = x.clamp(-0.3, 0.3));
    }
    fn reset(&mut self) {}
}

/// Holds back 1.7 s, and breaks if it gets more than 50 ms at once: a part that much of whose work is due when the music ends.
struct Patient(std::collections::VecDeque<f64>, usize);

impl Process for Patient {
    fn process(&mut self, block: &mut [f64]) {
        assert!(block.len() <= self.1 / 20, "{} samples at once", block.len());
        for x in block {
            self.0.push_back(*x);
            *x = self.0.pop_front().unwrap();
        }
    }
    fn reset(&mut self) {
        self.0.iter_mut().for_each(|x| *x = 0.0);
    }
    fn delay(&self) -> usize {
        self.0.len()
    }
}

/// Lets nothing through while it is shut: the worker stands in the middle of a block. And it can break, once.
#[derive(Clone, Default)]
pub struct Door(Arc<std::sync::atomic::AtomicU32>);

impl Door {
    pub fn shut(&self) {
        self.0.store(1, std::sync::atomic::Ordering::SeqCst);
    }
    pub fn open(&self) {
        self.0.store(0, std::sync::atomic::Ordering::SeqCst);
    }
    /// Lets `blocks` more through, and breaks.
    pub fn break_after(&self, blocks: u32) {
        self.0.store(3 + blocks, std::sync::atomic::Ordering::SeqCst);
    }
    /// Lets `blocks` more through, and is shut.
    pub fn shut_after(&self, blocks: u32) {
        self.0.store(1000 + blocks, std::sync::atomic::Ordering::SeqCst);
    }
    pub fn has_somebody(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst) == 2
    }
    pub fn wait_for_somebody(&self) {
        while !self.has_somebody() {
            std::thread::sleep(Duration::from_micros(50));
        }
    }
    /// As the process "door".
    pub fn add_to(&self, registry: &mut Registry) {
        let door = self.clone();
        registry.add_process("door", Arc::new(move |s| Some((0..s.channels).map(|_| Box::new(door.clone()) as Box<dyn Process>).collect())));
    }
}

impl Process for Door {
    fn process(&mut self, _: &mut [f64]) {
        use std::sync::atomic::Ordering::SeqCst;
        assert!(self.0.compare_exchange(3, 0, SeqCst, SeqCst).is_err(), "this part is broken, as the test wants");
        let _ = self.0.fetch_update(SeqCst, SeqCst, |n| if n == 1000 { Some(1) } else { (n > 3).then(|| n - 1) });
        while matches!(self.0.load(SeqCst), 1 | 2) {
            let _ = self.0.compare_exchange(1, 2, SeqCst, SeqCst);
            std::thread::sleep(Duration::from_micros(50));
        }
    }
    fn reset(&mut self) {}
}

struct Spoiler(f64, usize);

impl Process for Spoiler {
    fn process(&mut self, block: &mut [f64]) {
        for x in block {
            self.1 += 1;
            if self.1 % 30_000 == 0 {
                *x = self.0;
            }
        }
    }
    fn reset(&mut self) {}
}

/// `simple-2`, 2048 bits late.
struct Late(Box<dyn Modulator>, std::collections::VecDeque<u8>);

impl Modulator for Late {
    fn process(&mut self, input: &[f64], output: &mut [u8]) {
        self.0.process(input, output);
        for y in output {
            self.1.push_back(*y);
            *y = self.1.pop_front().unwrap();
        }
    }
    fn reset(&mut self) {}
    fn overloads(&self) -> u64 {
        0
    }
    fn delay(&self) -> usize {
        2048
    }
}

/// Left becomes right and right left, 300 frames late: no lane can do that alone.
struct Swap([Vec<f64>; 2]);

impl LinkedProcess for Swap {
    fn process(&mut self, channels: &mut [&mut [f64]]) {
        let [l, r] = channels else { panic!("two channels") };
        assert_eq!(l.len(), r.len());
        l.swap_with_slice(r);
        for (block, held) in [l, r].into_iter().zip(&mut self.0) {
            for x in block.iter_mut() {
                held.rotate_left(1);
                *x = std::mem::replace(&mut held[299], *x);
            }
        }
    }
    fn reset(&mut self) {}
    fn delay(&self) -> usize {
        300
    }
}

impl LinkedProcess for Faulty {
    fn process(&mut self, channels: &mut [&mut [f64]]) {
        Process::process(self, channels[0]);
    }
    fn reset(&mut self) {}
}

pub struct Bench {
    pub engine: CoreEngine,
    pub server: Server,
}

impl Bench {
    /// Muted.
    pub fn new(outputs: Vec<OutputConfig>) -> Bench {
        Bench::with_buffer(outputs, 400)
    }

    pub fn with_buffer(outputs: Vec<OutputConfig>, buffer_ms: u32) -> Bench {
        Bench::with_parts(outputs, buffer_ms, |_| {})
    }

    /// `more`: parts beside the usual ones.
    pub fn with_parts(outputs: Vec<OutputConfig>, buffer_ms: u32, more: impl FnOnce(&mut Registry)) -> Bench {
        Self::with_target(outputs, buffer_ms, FakeOptions::manual(), more)
    }

    /// The same with a target that asks for more or less at a time.
    pub fn with_target(outputs: Vec<OutputConfig>, buffer_ms: u32, target: FakeOptions, more: impl FnOnce(&mut Registry)) -> Bench {
        Self::with_config(outputs, buffer_ms, target, |c| more(&mut c.registry))
    }

    pub fn with_config(outputs: Vec<OutputConfig>, buffer_ms: u32, target: FakeOptions, change: impl FnOnce(&mut Config)) -> Bench {
        let server = Server::start();
        let mut registry = Registry::new();
        dsp_basic::register(&mut registry);
        dsp_ladder::register(&mut registry);
        dsp_level::register(&mut registry);
        dsp_dsd_compensated::register(&mut registry);
        dsp_rebuild_peaks::register(&mut registry);
        let long = registry.about(Kind::Filter, "kaiser-long").unwrap().clone().recommended_hires();
        registry.describe(Kind::Filter, "kaiser-long", long);
        for bad in 0..2 {
            registry.add_process(["bad-left", "bad-right"][bad], Arc::new(move |s| Some((0..s.channels).map(|c| Box::new(Faulty(if c == bad { 50_000 } else { usize::MAX })) as Box<dyn Process>).collect())));
        }
        // The second takes its time to be made, as a long filter does.
        for (name, ms) in [("between", 0), ("between-slow", 60)] {
            registry.add_filter(name, Arc::new(move |from, to, n| {
                std::thread::sleep(Duration::from_millis(ms));
                Some((0..n).map(|_| Box::new(Between { step: from as f64 / to as f64, place: 0.0, taken: 0.0, last: 0.0 }) as Box<dyn Resampler>).collect())
            }));
        }
        // Works at the rates of music only, not behind a filter.
        registry.add_process("half-low", Arc::new(|s| (s.rate_hz <= 192_000).then(|| (0..s.channels).map(|_| Box::new(Half) as Box<dyn Process>).collect())));
        // The same for a part that says there is nothing to do elsewhere, and one that wants the samples of the file.
        registry.add_process("half-96k", Arc::new(|s| (s.rate_hz == 96_000).then(|| (0..s.channels).map(|_| Box::new(Half) as Box<dyn Process>).collect())));
        registry.describe(Kind::Process, "half-96k", About::new("", "", Cost::Low).offers(|_, hz| hz == 96_000).idle_elsewhere());
        registry.add_process("half-source", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(Half) as Box<dyn Process>).collect())));
        registry.describe(Kind::Process, "half-source", About::new("", "", Cost::Low).source_only());
        registry.add_process("rough", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(Rough) as Box<dyn Process>).collect())));
        for (name, told) in [("holds-200ms", true), ("late-200ms", false)] {
            registry.add_process(name, Arc::new(move |s| Some((0..s.channels).map(|_| Box::new(Holds(vec![0.0; s.rate_hz as usize / 5].into(), told)) as Box<dyn Process>).collect())));
        }
        registry.add_process("patient", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(Patient(vec![0.0; s.rate_hz as usize * 17 / 10].into(), s.rate_hz as usize)) as Box<dyn Process>).collect())));
        registry.add_process("four-times", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(FourTimes) as Box<dyn Process>).collect())));
        registry.add_process("half", Arc::new(|s| Some((0..s.channels).map(|_| Box::new(Half) as Box<dyn Process>).collect())));
        for (name, bad) in [("spoils-nan", f64::NAN), ("spoils-infinite", f64::INFINITY), ("spoils-huge", 1e300)] {
            registry.add_process(name, Arc::new(move |s| Some((0..s.channels).map(|_| Box::new(Spoiler(bad, 0)) as Box<dyn Process>).collect())));
        }
        let simple = registry.modulator("simple-2").unwrap();
        registry.add_modulator("late", Arc::new(move |s| Some(simple(s)?.into_iter().map(|m| Box::new(Late(m, vec![0x69; 256].into())) as Box<dyn Modulator>).collect())));
        registry.add_linked_process("swap", Arc::new(|_| Some(Box::new(Swap([vec![0.0; 300], vec![0.0; 300]])) as Box<dyn LinkedProcess>)));
        // Its ceiling lies at half of full scale: a sample over it is seen, and not only cut off.
        registry.add_linked_process("limiter-at-half", Arc::new(|s| {
            let half = LimiterSettings { ceiling: 0.5, threshold: 0.5, ..LimiterSettings::PCM };
            Some(Box::new(LinkedLimiter::new(s.rate_hz, s.channels, half)) as Box<dyn LinkedProcess>)
        }));
        registry.add_linked_process("bad-both", Arc::new(|_| Some(Box::new(Faulty(50_000)) as Box<dyn LinkedProcess>)));
        let mut config = Config {
            outputs,
            registry,
            loader: engine_loader::Config::new(&[&server.origin()]).unwrap(),
            realtime: false,
            output_cpu: None,
            event_cpu: None,
            two_threads: true,
            buffer_ms,
        };
        change(&mut config);
        let sender = Sender::new_fake(&FakeOptions { capture_bytes: 256 << 20, ..target }).unwrap();
        let mut engine = CoreEngine::new(config, sender).unwrap();
        // Any test can be run with the other way to make changes: `ZF_CHANGES=in-buffer`.
        if let Some(changes) = std::env::var("ZF_CHANGES").ok().map(|n| engine_core::Changes::of(&n).expect("no such way")) {
            [PLAIN, FULL].into_iter().for_each(|o| engine.set_changes(o, changes));
        }
        Bench { engine, server }
    }

    /// The usual outputs, with `output` active at its start level.
    pub fn on(output: Output) -> Bench {
        let mut b = Bench::new(outputs());
        b.activate(output);
        b
    }

    pub fn activate(&mut self, output: Output) {
        let level = outputs()[output.index()].limits.start();
        activate(&mut self.engine, output, level).unwrap();
    }

    /// Runs `what` while the target goes on asking, as a real one does.
    pub fn while_it_asks(&mut self, what: impl FnOnce(&mut CoreEngine)) {
        let (sender, over) = (self.engine.sender().clone(), std::sync::atomic::AtomicBool::new(false));
        std::thread::scope(|s| {
            s.spawn(|| {
                while !over.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = sender.fake().advance(5_000_000);
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            what(&mut self.engine);
            over.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }

    /// Serves a track of noise and tones under its name and returns its samples, interleaved.
    pub fn track(&self, name: &str, seconds: f64, rate: u32, bits: u32, channels: u32) -> Vec<i32> {
        let f = self.make(name, seconds, rate, bits, channels);
        self.server.ok(&path(name), &f.bytes);
        f.samples
    }

    pub fn make(&self, name: &str, seconds: f64, rate: u32, bits: u32, channels: u32) -> flac::Flac {
        let seed = name.bytes().fold(7, |s, b| s * 31 + b as u64);
        encode(&Spec { seed, ..Spec::new(rate, bits, channels, (seconds * rate as f64) as usize) })
    }

    pub fn item(&self, name: &str) -> Item {
        Item {
            item_id: id(name),
            url: self.server.url(&path(name)),
            trim_db: 0.0,
            mime: None,
            size_bytes: None,
            duration_s: None,
            title: None,
            artist: None,
            album: None,
        }
    }

    pub fn items(&self, names: &[&str]) -> Vec<Item> {
        names.iter().map(|n| self.item(n)).collect()
    }

    /// The queue `names`, started at its first row and settled.
    pub fn play(&mut self, names: &[&str]) {
        let items = self.items(names);
        self.engine.set_queue(&items, Some(start(names[0]))).unwrap();
        self.settle();
    }

    pub fn settle(&self) {
        assert!(self.engine.settle(PATIENCE), "the engine did not settle: {:?}", self.engine.status());
    }

    /// Moves the output's clock, in steps the ring covers.
    pub fn advance(&self, seconds: f64) {
        for _ in 0..(seconds * 1000.0 / STEP_MS as f64).round() as u64 {
            self.tick();
        }
    }

    pub fn tick(&self) {
        self.engine.sender().fake().advance(STEP_MS * 1_000_000).unwrap();
        self.settle();
    }

    /// Lets the clock run until the engine has stopped.
    pub fn play_out(&self) {
        // A target that preloads plays in real time, whatever the clock of the fake says.
        let began = std::time::Instant::now();
        while began.elapsed() < PATIENCE {
            if self.status().state == State::Stopped {
                return;
            }
            self.tick();
        }
        panic!("it does not come to an end: {:?}", self.status());
    }

    /// Lets the clock run until `what` is true of the status.
    pub fn until(&self, what: impl Fn(&Status) -> bool) -> Status {
        for _ in 0..2_000 {
            let s = self.status();
            if what(&s) {
                return s;
            }
            self.tick();
        }
        panic!("it does not happen: {:?}", self.status());
    }

    /// Never a track that plays with its rate not known: track, play serial, state and rate change together.
    pub fn status(&self) -> Status {
        let s = self.engine.status();
        assert!(s.output_rate_hz.is_some() || matches!(s.state, State::Loading | State::Stopped), "{s:?}");
        s
    }

    /// Everything the `n`-th opened output was sent, over all its streams.
    pub fn sent(&self, n: u32) -> Vec<i32> {
        let fake = self.engine.sender().fake();
        let (_, bytes) = fake.block_count(n).unwrap();
        words(&fake.stream_bytes(n, bytes as usize).unwrap())
    }

    /// How often an output was opened.
    pub fn opened(&self) -> u32 {
        self.engine.sender().fake().calls().iter().filter(|c| c.name == "open").count() as u32
    }

    /// How many streams were started.
    pub fn opened_streams(&self) -> usize {
        self.engine.sender().fake().calls().iter().filter(|c| c.name == "start" && c.result.is_ok()).count()
    }

    /// The control calls the sender got, as "start 44100".
    pub fn calls(&self) -> Vec<String> {
        self.engine.sender().fake().calls().iter().map(|c| format!("{} {}{}", c.name, c.rate_hz, if c.result.is_ok() { "" } else { " refused" })).collect()
    }

    /// Nothing was made up for want of samples.
    pub fn assert_no_underrun(&self) {
        assert_eq!((self.status().underruns, self.engine.underrun_frames()), (0, 0));
    }
}

pub fn path(name: &str) -> String {
    format!("/t/{name}.flac")
}

pub fn start(name: &str) -> Start {
    Start { item_id: id(name), position_s: 0.0, play: true }
}

pub fn words(bytes: &[u8]) -> Vec<i32> {
    bytes.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// A track's samples as the DAC's words: at the top of 32 bits, mono in both channels.
pub fn on_the_wire(samples: &[i32], bits: u32, channels: u32) -> Vec<i32> {
    samples.iter().flat_map(|s| std::iter::repeat_n(*s << (32 - bits), if channels == 1 { 2 } else { 1 })).collect()
}

pub fn arc(bytes: &[u8]) -> Arc<Vec<u8>> {
    Arc::new(bytes.to_vec())
}

/// Compares two streams without printing them.
#[track_caller]
pub fn assert_same(got: &[i32], want: &[i32]) {
    if let Some(i) = got.iter().zip(want).position(|(a, b)| a != b) {
        panic!("word {i} of {} is {}, not {}", want.len(), got[i], want[i]);
    }
    assert_eq!(got.len(), want.len(), "the stream has another length");
}

/// The place of the first long run of zeros and its length, in frames.
#[track_caller]
pub fn silence(stereo: &[i32]) -> (usize, usize) {
    let frames: Vec<bool> = stereo.chunks_exact(2).map(|f| f == [0, 0]).collect();
    let from = frames.windows(200).position(|w| w.iter().all(|z| *z)).expect("there is no silence");
    let to = frames[from..].iter().position(|z| !*z).map_or(frames.len(), |n| from + n);
    (from, to - from)
}
