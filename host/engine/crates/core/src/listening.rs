// SPDX-License-Identifier: MIT
//! The two versions of a blind listening test: made before it, played during it.
//!
//! **Everything that is heard is finished before the first round.** Both chains, A with the choice that plays and B with the changes, run over the passage
//! one after the other, faster or slower than real time, and what they give, the DAC's words, stays in RAM. During the test only
//! [`dsp_seam::Between`] runs, over words that are there: neither the load nor the time it takes can depend on what is heard, a filter that
//! is too slow for this computer can be compared as well, and the hearing model has judged the very words that are played.
//!
//! What makes the comparison fair ([`make`]):
//!
//! 1. One passage of the track, with a second of the music ahead of it run through the chain and dropped, so that no filter begins in it.
//! 2. The delay between the two is taken off, to a frame of the output.
//! 3. The louder one is turned down, in its own chain, until both are equally loud by the model over this passage. Nothing is ever turned up: the
//!    test is at most as loud as the music was.
//! 4. A small known difference, in three steps, is made of A to check the listener with.
//! 5. The model says how far the difference lies from the threshold, and whether a cross-fade between the two would tell.
//!
//! The versions are made at the level of the test, also what bass and treble get of it. Turned down later, finished words are scaled: the boost stays that
//! of the test, which is less than the lower level asks for and never more.
//!
//! The page is `docs/dsp/listening-test.md`.

use crate::chain::{Chain, FADE_S, Front, Made, Music, Part};
use crate::choice::Parts;
use crate::level::Loud;
use crate::ring::Kind;
use crate::shared::{ROUNDING_DB, lock};
use dsp_api::Level;
use dsp_hearing::{Ear, Heard, Spot, check};
use dsp_seam::Between;
use dsp_source_care::loudness::Loudness;
use engine_control::engine::{Compare, ItemId, ListeningReport, ListeningSpot, ListeningStage};
use engine_loader::Track;
use engine_sender::Format;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CHANNELS: usize = 2;
/// Silence between two rounds of the loop.
const GAP_S: f64 = 0.25;
/// Music ahead of the passage that the chain hears and nobody else.
const BEFORE_S: f64 = 1.0;
const BEFORE_SEARCH_S: f64 = 0.25;
/// The shortest and the longest passage.
// SOURCE: public | short passages find more than long ones: docs/research/dsp/05-psychoacoustics-audibility/listening-test-methodology.md
pub(crate) const PASSAGE_S: (f64, f64) = (2.0, 30.0);
/// The search ends after this time with what it has.
const SEARCH: Duration = Duration::from_secs(45);
/// Of the RAM of all versions together.
const RAM: u64 = 1 << 30;
/// The two are equally loud when no more than this is left, and so often each is made again for it. A limiter gives back some of what one is turned
/// down by, so a few steps may be needed.
const EQUAL_DB: f64 = 0.02;
const TURNS: usize = 10;
/// A half-way sound this near the threshold tells that there was a cross-fade: then every switch dips.
// SOURCE: own | half of what the best listener tells apart in one look
const BLEND_DB: f64 = -6.0;
/// A difference beside the music counts for this much less than one of level when places are compared: the model's masking is that cautious.
// SOURCE: own | 25 dB in the model against about 13 dB, the usual target of a codec's noise-to-mask ratio
const CAUTION_DB: f64 = 12.0;

pub(crate) const STOPPED: &str = "given up";
const TAKEN: &str = "something else was started before both versions were made. Play the track of the test and prepare it again";

/// The versions and what the worker needs to play them.
pub(crate) struct Show {
    pub parts: Arc<Parts>,
    /// The worker's stream wants one; it plays nothing.
    chain: Mutex<Option<Chain>>,
    versions: Vec<Vec<i32>>,
    pub level_db: f32,
    /// The loudest that any of the versions can be.
    loud: Loud,
    pub item: ItemId,
    pub from_s: f64,
    /// Where the passage begins, and the frames of a loop with its silence.
    from: u64,
    frames: usize,
    rate_hz: u32,
    bits: u32,
    dips: bool,
}

impl Show {
    pub fn versions(&self) -> usize {
        self.versions.len()
    }
    pub fn take_chain(&self) -> Option<Chain> {
        lock(&self.chain).take()
    }
    pub fn keep_chain(&self, chain: Chain) {
        *lock(&self.chain) = Some(chain);
    }
}

/// A show that is on.
pub(crate) struct Stage {
    pub show: Arc<Show>,
    between: Between,
    at: usize,
    /// The number of the version asked for last.
    press: u64,
    /// What all versions are turned down by, and what they were in the block before.
    down_db: f32,
    before_db: f32,
}

impl Stage {
    pub fn new(show: Arc<Show>, version: usize, press: u64, level: Level) -> Stage {
        let mut between = Between::new(show.rate_hz, show.bits, show.dips);
        // In from silence, and not above the level asked for.
        between.set_gain(0.0);
        while !between.is_steady() {
            between.process(|_| &[0; 2], &mut [0; 2]);
        }
        between.go(version);
        let mut stage = Stage { show, between, at: 0, press, down_db: 0.0, before_db: 0.0 };
        stage.set_level(level);
        stage.before_db = stage.down_db;
        stage
    }

    pub fn go(&mut self, version: usize, press: u64) {
        if version < self.show.versions.len() {
            self.between.go(version);
            self.press = press;
        }
    }
    /// The number of the version that the block made last ends with. `None` during a switch.
    pub fn sounds(&self) -> Option<u64> {
        (!self.between.is_moving()).then_some(self.press)
    }
    /// Never up, and under the ceiling with what bass and treble have been given.
    pub fn set_level(&mut self, level: Level) {
        let over = self.show.loud.most_db - level.ceiling_db as f32;
        self.down_db = (level.volume_db as f32 - self.show.level_db).min(if over > ROUNDING_DB { -over } else { 0.0 }).min(0.0);
    }
    /// How loud the next sample can be, and every later one. The same for every version, whatever each of them was turned down by.
    pub fn now(&self) -> Loud {
        let (loud, down_db) = (self.show.loud, self.down_db.max(self.before_db));
        Loud { gain_db: loud.gain_db + down_db, most_db: loud.most_db + down_db }
    }

    /// The next frames. `track`: the number the worker has given it.
    pub fn play(&mut self, frames: usize, paused: bool, track: u32, out: &mut Made) {
        // The gain gets there within the block.
        out.loud = self.now();
        self.before_db = self.down_db;
        self.between.set_gain(if paused { 0.0 } else { dsp_basic::gain::from_db(self.down_db as f64) });
        out.parts.clear();
        out.words.clear();
        out.words.resize(frames * CHANNELS, 0);
        let mut done = 0;
        while done < frames {
            let pos = self.show.from + self.at as u64;
            if paused && self.between.is_steady() {
                out.parts.push(Part { kind: Kind::Paused, track, pos, music: 0, frames: frames - done });
                return;
            }
            let n = (frames - done).min(self.show.frames - self.at);
            let (show, at) = (&self.show, self.at * CHANNELS);
            self.between.process(|v| &show.versions[v][at..at + n * CHANNELS], &mut out.words[done * CHANNELS..(done + n) * CHANNELS]);
            out.parts.push(Part { kind: Kind::Track, track, pos, music: 0, frames: n });
            self.at = (self.at + n) % self.show.frames;
            done += n;
        }
    }
}

/// What is asked for, with everything looked up. Small: the versions can be made from it again, to the same words, once they were let go of.
#[derive(Clone)]
pub(crate) struct Order {
    pub ask: Compare,
    pub a: Arc<Parts>,
    pub b: Arc<Parts>,
    /// Where the volume stands, and the ceiling.
    pub level: Level,
    pub trim_db: f32,
    pub item: ItemId,
    pub profile: usize,
}

impl Order {
    /// The same versions as in this report, without another search.
    fn again(&self, r: &ListeningReport) -> Order {
        let ask = Compare { passage: Some((r.from_s, r.to_s)), check: r.steps.first().map(|s| s.0.clone()), ..self.ask.clone() };
        Order { ask, ..self.clone() }
    }
}

/// The preparation as the control side sees it.
pub(crate) struct Prep {
    pub order: Order,
    pub state: Mutex<PrepState>,
}

pub(crate) struct PrepState {
    pub stage: ListeningStage,
    pub report: Option<Arc<ListeningReport>>,
    pub show: Option<Arc<Show>>,
    /// Tells the work under way to stop.
    stop: Option<Arc<AtomicBool>>,
}

/// One run of the work: the versions are made the first time, or again. Once it was stopped it changes nothing any more.
pub(crate) struct Job {
    prep: Arc<Prep>,
    stop: Arc<AtomicBool>,
}

impl Prep {
    pub fn new(order: Order) -> Arc<Prep> {
        Arc::new(Prep { order, state: Mutex::new(PrepState { stage: ListeningStage::None, report: None, show: None, stop: None }) })
    }
    pub fn job(self: &Arc<Prep>) -> Job {
        let mut s = lock(&self.state);
        s.stage = ListeningStage::Preparing(0.0, "waiting for the track");
        let stop = Arc::new(AtomicBool::new(false));
        s.stop = Some(stop.clone());
        Job { prep: self.clone(), stop }
    }
    pub fn stop(&self) {
        if let Some(stop) = lock(&self.state).stop.take() {
            stop.store(true, Relaxed);
        }
    }
    /// Something else plays now, or nothing. The versions can be a gigabyte: neither those that are there are kept, nor those that are being made.
    pub fn let_go(&self) {
        let mut s = lock(&self.state);
        let working = s.stop.take().inspect(|stop| stop.store(true, Relaxed)).is_some();
        if s.show.take().is_some() || working {
            // Without a report there was no test yet that could go on.
            s.stage = if s.report.is_some() { ListeningStage::LetGo } else { ListeningStage::Failed(TAKEN.into()) };
        }
    }
}

impl Job {
    fn tell(&self, share: f64, doing: &'static str) -> Result<(), String> {
        let mut s = lock(&self.prep.state);
        if self.stop.load(Relaxed) {
            return Err(STOPPED.into());
        }
        s.stage = ListeningStage::Preparing(share.clamp(0.0, 1.0), doing);
        Ok(())
    }
    /// Makes the versions, the first time or again. `find`: the track, once it is there.
    pub fn work(&self, mut find: impl FnMut() -> Result<Option<Arc<Track>>, String>) -> Result<(Show, ListeningReport), String> {
        let track = loop {
            self.tell(0.0, "waiting for the track")?;
            match find()? {
                Some(t) => break t,
                None => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        let (report, order) = (lock(&self.prep.state).report.clone(), &self.prep.order);
        make(&report.map_or_else(|| order.clone(), |r| order.again(&r)), &track, self)
    }
    pub fn done(&self, made: Result<(Show, ListeningReport), String>) {
        let mut s = lock(&self.prep.state);
        if self.stop.load(Relaxed) {
            return;
        }
        s.stop = None;
        match made {
            Ok((show, report)) => {
                (s.stage, s.show) = (ListeningStage::Ready, Some(Arc::new(show)));
                // Made again, they are what they were.
                s.report.get_or_insert_with(|| Arc::new(report));
            }
            Err(why) => s.stage = ListeningStage::Failed(why),
        }
    }
}

/// Where the samples come from: the track, or the same music with a known difference in it.
struct Source<'a> {
    track: &'a Track,
    /// Words of 32 bits from this frame of the track on.
    made: Option<(u64, Vec<i32>)>,
}

impl Source<'_> {
    fn channels(&self) -> usize {
        self.track.format().channels as usize
    }
    fn bits(&self) -> u32 {
        if self.made.is_some() { 32 } else { self.track.format().bits }
    }
    fn read(&self, at: u64, out: &mut [i32]) -> usize {
        let Some((from, words)) = &self.made else { return self.track.read(at, out) };
        let c = self.channels();
        let Some(rest) = at.checked_sub(*from).and_then(|i| words.get(i as usize * c..)) else { return 0 };
        let n = rest.len().min(out.len());
        out[..n].copy_from_slice(&rest[..n]);
        n / c
    }
}

/// One of the chains, and the way to have a passage of it.
struct Maker<'a> {
    chain: Chain,
    job: &'a Job,
    /// Of the test, with what this version gives bass and treble at it.
    level: Level,
    /// The loudest of all passages made.
    most_db: f32,
    trim_db: f32,
    fresh: bool,
    made: Made,
    samples: Vec<i32>,
}

/// A stretch in source frames, the music ahead of it that is dropped, and how many frames of the output more.
struct Stretch {
    from: u64,
    to: u64,
    before_s: f64,
    later: u64,
    gap_s: f64,
}

impl<'a> Maker<'a> {
    fn new(order: &Order, parts: &Arc<Parts>, music: Music, job: &'a Job) -> Result<Maker<'a>, String> {
        let level = Level { reference_db: parts.choice.loudness.reference_db(), ..order.level };
        let chain = Chain::new(Front::make(parts, music)?, level)?;
        Ok(Maker { chain, job, level, most_db: f32::NEG_INFINITY, trim_db: order.trim_db, fresh: true, made: Made::default(), samples: Vec::new() })
    }

    fn frames(&self, s: &Stretch) -> usize {
        (self.chain.place(s.to) - self.chain.place(s.from)) as usize + (self.chain.rate_hz as f64 * s.gap_s) as usize
    }

    /// The passage, softer by this much than the level of the test. That is no turn of the volume: what bass and treble are given stays. In and out
    /// of silence in 10 ms, and the silence behind it as the chain makes it. Every chain gets the same blocks, so two chains that are the same give the
    /// same words.
    fn passage(&mut self, source: &Source, s: &Stretch, down_db: f64) -> Result<Vec<i32>, String> {
        let rate = self.chain.rate_hz as f64;
        let start = s.from.saturating_sub((source.track.format().rate as f64 * s.before_s) as u64);
        if !self.fresh {
            self.chain.restart(0, start);
            self.chain.rest(&mut self.made, None)?;
        }
        self.fresh = false;
        self.chain.restart(0, start);
        let l = self.level;
        self.chain.start_at(Level { volume_db: l.volume_db + down_db, reference_db: l.reference_db.map(|r| r + down_db), ceiling_db: l.ceiling_db + down_db });
        let skip = (self.chain.place(s.from) - self.chain.place(start) + s.later) as usize;
        let music = (self.chain.place(s.to) - self.chain.place(s.from)) as usize;
        let (whole, fade, block) = (self.frames(s), (rate * FADE_S) as usize, (rate / 25.0) as usize);
        let mut words = Vec::new();
        words.try_reserve_exact(whole * CHANNELS).map_err(|_| "there is not enough free memory for this passage".to_string())?;
        let (mut at, mut taken, mut come, mut most_db) = (start, 0, 0, self.most_db);
        let first = Cell::new(skip);
        let mut keep = |made: &Made, words: &mut Vec<i32>| {
            let from = first.get().saturating_sub(come).min(made.words.len() / CHANNELS);
            come += made.words.len() / CHANNELS;
            most_db = most_db.max(made.loud.most_db);
            let room = whole * CHANNELS - words.len();
            words.extend(made.words[from * CHANNELS..].iter().take(room));
        };
        let end = skip + music - fade;
        while taken < end {
            if self.job.stop.load(Relaxed) {
                return Err(STOPPED.into());
            }
            while self.chain.pending() < block + fade && !self.chain.closed() || self.chain.closed() && at == start {
                let c = source.channels();
                self.samples.resize(self.chain.source_frames(block).max(1) * c, 0);
                let n = source.read(at, &mut self.samples);
                if n == 0 {
                    if self.chain.closed() {
                        break;
                    }
                    // What the parts ahead of the filter hold back comes out in pieces.
                    self.chain.end(self.chain.source_frames(block).max(1), None)?;
                    continue;
                }
                self.chain.feed(&self.samples[..n * c], c, source.bits(), self.trim_db, 0, at, None)?;
                at += n as u64;
            }
            if taken == skip {
                if self.chain.settle() > 0 {
                    // A shaper that adds a constant lets go of it in the silence behind the passage. The passage begins without it too, or every
                    // repeat would begin with a click.
                    for _ in 0..25 {
                        self.chain.silence(Kind::Idle, block, &mut self.made, None)?;
                        first.set(first.get() + block);
                        keep(&self.made, &mut words);
                    }
                }
                self.chain.begin_here();
            }
            let most = if taken < skip { skip } else { end } - taken;
            if self.chain.pending() == 0 {
                // The track is over.
                self.chain.silence(Kind::Idle, most.min(block), &mut self.made, None)?;
                taken += most.min(block);
            } else {
                let n = self.chain.next_run(most.min(block));
                self.chain.play(n, &mut self.made, None)?;
                taken += n;
            }
            keep(&self.made, &mut words);
        }
        self.chain.play_out(&mut self.made, None)?;
        keep(&self.made, &mut words);
        while words.len() < whole * CHANNELS {
            self.chain.silence(Kind::Idle, block, &mut self.made, None)?;
            keep(&self.made, &mut words);
        }
        self.most_db = most_db;
        Ok(words)
    }
}

/// How loud a sine at full scale is behind the chain, when the loudest three seconds of the track are `loud_spl`.
// SOURCE: public | loudness: ITU-R BS.1770-5; a sine at full scale in both channels has 0 LUFS
fn full_scale_spl(order: &Order, track: &Track, job: &Job) -> Result<f64, String> {
    let f = track.format();
    let c = f.channels as usize;
    let mut meter = Loudness::new(f.rate, &vec![2.0 / c as f64; c]);
    let (mut samples, mut channels) = (vec![0; f.rate as usize / 2 * c], vec![Vec::new(); c]);
    let mut at = 0;
    loop {
        if at % (f.rate as u64 * 20) == 0 {
            job.tell(0.0, "reading the track")?;
        }
        let n = track.read(at, &mut samples);
        if n == 0 {
            break;
        }
        for (i, own) in channels.iter_mut().enumerate() {
            own.clear();
            own.extend(samples[..n * c].iter().skip(i).step_by(c).map(|s| *s as f64 / (1u64 << (f.bits - 1)) as f64));
        }
        meter.push(&channels.iter().map(|x| &x[..]).collect::<Vec<_>>());
        at += n as u64;
    }
    let loudest = [meter.max_short_term(), meter.max_momentary()].into_iter().find(|l| l.is_finite() && *l > -70.0).unwrap_or(-20.0);
    let gain = order.level.volume_db + order.trim_db as f64 + order.a.output.pcm_trim_db as f64;
    Ok((order.ask.loud_spl - loudest - gain).clamp(40.0, 200.0))
}

/// The order in which the segments are looked at: soon some everywhere, then those between.
fn spread(n: usize) -> impl Iterator<Item = usize> {
    let bits = n.next_power_of_two().trailing_zeros();
    (0..n.next_power_of_two()).map(move |i| if bits == 0 { 0 } else { i.reverse_bits() >> (usize::BITS - bits) }).filter(move |i| *i < n)
}

fn spot(s: Spot, from_s: f64) -> ListeningSpot {
    s.db.is_finite().then_some((s.db, s.hz, from_s + s.at_s))
}

/// How much there is to hear, to compare one place with another.
fn weight(h: &Heard) -> f64 {
    h.level.db.max(h.noise.db.max(h.burst.db) - CAUTION_DB)
}

type Found = (Option<(f64, f64)>, f64, Vec<(f64, f64)>);

/// The passage in which the two differ most: where it begins and ends, the share of the track looked at, and the next best.
fn search(order: &Order, track: &Track, music: Music, ear: &Ear, job: &Job) -> Result<Found, String> {
    let (rate, total) = (track.format().rate as f64, track.frames());
    let places = places(total, (order.ask.length_s * rate) as u64);
    let n = places.len();
    let at = |i: usize| (places[i].0 as f64 / rate, places[i].1 as f64 / rate);
    if n < 2 {
        return Ok((Some(at(0)), 1.0, Vec::new()));
    }
    let mut makers = [Maker::new(order, &order.a, music, job)?, Maker::new(order, &order.b, music, job)?];
    let source = Source { track, made: None };
    let (began, mut lag, mut looked, mut found) = (Instant::now(), None, vec![false; n], Vec::new());
    for (done, i) in spread(n).enumerate() {
        if done > 0 && began.elapsed() > SEARCH {
            break;
        }
        job.tell((done as f64 / n as f64).max(began.elapsed().as_secs_f64() / SEARCH.as_secs_f64()) * 0.6, "looking for the place where the two differ most")?;
        looked[i] = true;
        let s = Stretch { from: places[i].0, to: places[i].1, before_s: BEFORE_SEARCH_S, later: 0, gap_s: 0.0 };
        let (a, b) = (makers[0].passage(&source, &s, 0.0)?, makers[1].passage(&source, &s, 0.0)?);
        let loud = ear.loudness(&a);
        let Some(gain) = ear.loudness(&b).gain_to(&loud) else { continue };
        let lag: i64 = *lag.get_or_insert_with(|| ear.lag(&a, &b));
        let (a, b) = (&a[(-lag).max(0) as usize * CHANNELS..], &b[lag.max(0) as usize * CHANNELS..]);
        found.push((i, weight(&ear.compare(a, b, gain + order.ask.volume_db as f64)), loud.at(0.0)));
    }
    // Where nothing differs, the loudest place.
    found.sort_by(|x, y| y.1.total_cmp(&x.1).then(y.2.total_cmp(&x.2)).then(x.0.cmp(&y.0)));
    let best = found.first().map(|(i, ..)| at(*i));
    let apart = |i: usize| best.is_none_or(|b| at(i).0 >= b.1 || at(i).1 <= b.0);
    let others = found.iter().skip(1).filter(|x| x.1.is_finite() && apart(x.0)).take(3).map(|(i, db, _)| (at(*i).0, *db)).collect();
    Ok((best, share(&places, &looked, total), others))
}

/// The passages that are looked at: one behind the other, and a last one that ends with the track, over part of the one before. Never none.
fn places(total: u64, len: u64) -> Vec<(u64, u64)> {
    let len = len.clamp(1, total.max(1));
    let mut all: Vec<_> = (0..total / len).map(|i| (i * len, (i + 1) * len)).collect();
    if total % len > 0 || all.is_empty() {
        all.push((total.saturating_sub(len), total));
    }
    all
}

/// How much of the track lies in the places that were looked at. They are in order.
fn share(places: &[(u64, u64)], looked: &[bool], total: u64) -> f64 {
    let (mut end, mut sum) = (0, 0);
    for (from, to) in places.iter().zip(looked).filter(|p| *p.1).map(|p| *p.0) {
        sum += to - from.max(end);
        end = to;
    }
    sum as f64 / total.max(1) as f64
}

/// Makes everything. `Err` is for people.
pub(crate) fn make(order: &Order, track: &Track, job: &Job) -> Result<(Show, ListeningReport), String> {
    let f = track.format();
    let music = Music::pcm(f.rate);
    while !track.is_complete() {
        if track.failure().is_some() {
            return Err("the track did not load whole".into());
        }
        job.tell(0.0, "waiting for the track")?;
        std::thread::sleep(Duration::from_millis(50));
    }
    let (rate_hz, wire) = match (order.a.stream_for(music), order.b.stream_for(music)) {
        (Some((_, a, _)), _) if a.format != Format::PcmS32 => return Err("DSD goes out here, and between two streams of DSD there is no switch without a sound: choose a PCM format for the test".into()),
        (Some((rate, a, _)), Some((other, b, _))) if (rate, a) == (other, b) => (rate, a),
        (Some((rate, a, _)), Some((other, b, _))) if a.format == b.format => {
            return Err(format!("the present setting comes out at {rate} Hz and the other one at {other} Hz. The DAC would have to change its clock at every switch, and that is heard. Choose a format or a filter with which both have one rate"));
        }
        (Some(_), Some(_)) => return Err("one of the two goes out as PCM and the other one as DSD: the DAC would have to change over at every switch, and that is heard".into()),
        _ => return Err("one of the two cannot play this track at all".into()),
    };
    debug_assert_eq!(wire.frame_hz, rate_hz);
    let spl = full_scale_spl(order, track, job)?;
    let ear = Ear::new(rate_hz, spl).ok_or("there is no hearing model for this rate")?;
    let duration = track.duration_s();
    let (passage, looked_at, others) = match order.ask.passage {
        Some(p) => (Some(p), None, Vec::new()),
        None => {
            let (p, share, others) = search(order, track, music, &ear, job)?;
            (p, Some(share), others)
        }
    };
    let silent = || "there is nothing but silence in this passage".to_string();
    let (from_s, to_s) = passage.ok_or_else(silent)?;
    let to_s = to_s.min(duration);
    if !(to_s - from_s >= PASSAGE_S.0 - 1e-6 && to_s - from_s <= PASSAGE_S.1 + 1e-6) {
        return Err(format!("the passage has to last {} to {} seconds", PASSAGE_S.0, PASSAGE_S.1));
    }
    let frame = |s: f64| (s * f.rate as f64).round() as u64;
    let stretch = |later: u64| Stretch { from: frame(from_s), to: frame(to_s).min(track.frames()), before_s: BEFORE_S, later, gap_s: GAP_S };
    job.tell(0.6, "making version A")?;
    let mut a = Maker::new(order, &order.a, music, job)?;
    let frames = a.frames(&stretch(0));
    let versions = 2 + 3;
    if (frames * CHANNELS * 4 * versions) as u64 > RAM {
        let most = RAM as f64 / (rate_hz as usize * CHANNELS * 4 * versions) as f64 - GAP_S;
        return Err(format!("at {rate_hz} Hz a passage can last {} seconds at most: there are {versions} versions of it to keep in memory", most.floor()));
    }
    let plays = Source { track, made: None };
    let (mut down, mut later) = ([0.0f64; 2], [0u64; 2]);
    let mut words = [a.passage(&plays, &stretch(0), 0.0)?, Vec::new()];
    job.tell(0.7, "making version B")?;
    let mut b = Maker::new(order, &order.b, music, job)?;
    words[1] = b.passage(&plays, &stretch(0), 0.0)?;
    // Equally late and equally loud: each of the two is made again when something is to be changed in it.
    let lag = ear.lag(&words[0], &words[1]);
    let mut left = 0.0;
    for turn in 0..=TURNS {
        let gain = ear.loudness(&words[1]).gain_to(&ear.loudness(&words[0])).ok_or_else(silent)?;
        left = gain;
        if (gain.abs() <= EQUAL_DB || turn == TURNS) && (turn > 0 || lag == 0) {
            break;
        }
        job.tell(0.75 + 0.1 * turn as f64 / TURNS as f64, "making both equally loud")?;
        let before = (down, later);
        if turn == 0 {
            later = [(-lag).max(0) as u64, lag.max(0) as u64];
        }
        if gain.abs() > EQUAL_DB {
            down[1] += gain;
            let up = down[0].max(down[1]);
            down = down.map(|d| d - up);
        }
        for (i, maker) in [&mut a, &mut b].into_iter().enumerate() {
            if (down[i], later[i]) != (before.0[i], before.1[i]) {
                words[i] = maker.passage(&plays, &stretch(later[i]), down[i])?;
            }
        }
    }
    if left.abs() > EQUAL_DB {
        return Err(format!("the two cannot be made equally loud: {:.2} dB are left", left.abs()));
    }
    let left_lu = {
        let meter = |w: &[i32]| {
            let channel = |c: usize| w.iter().skip(c).step_by(CHANNELS).map(|x| *x as f64 / 2f64.powi(31)).collect::<Vec<_>>();
            let mut m = Loudness::new(rate_hz, &[1.0; 2]);
            m.push(&[&channel(0), &channel(1)]);
            m.integrated()
        };
        meter(&words[0]).zip(meter(&words[1])).map(|(a, b)| b - a)
    };
    if order.ask.volume_db < 0.0 {
        down[1] += order.ask.volume_db as f64;
        words[1] = b.passage(&plays, &stretch(later[1]), down[1])?;
    }
    let most_db = b.most_db;
    drop(b);
    job.tell(0.85, "asking the hearing model")?;
    // The silence apart, and a little of the end with it, so that every moment is in one of the two.
    let part = |from: usize, to: usize| ear.compare(&words[0][from * CHANNELS..to * CHANNELS], &words[1][from * CHANNELS..to * CHANNELS], 0.0);
    let gap = (rate_hz as f64 * GAP_S) as usize;
    let near = (frames - gap).saturating_sub(gap);
    let heard_music = part(0, frames - gap);
    let heard = heard_music.or(part(near, frames).later(near as f64 / rate_hz as f64));
    let same = words[0] == words[1];
    // The check, on the music as it comes from the file.
    let s = stretch(later[0]);
    let margin = |s_: f64| (s_ * f.rate as f64) as u64;
    let first = s.from.saturating_sub(margin(BEFORE_S + 0.1));
    let count = (s.to - first) + margin(3.0);
    let channels = f.channels as usize;
    let mut plain = vec![0; count as usize * channels];
    let read = track.read(first, &mut plain);
    plain.truncate(read * channels);
    let inside = &plain[(s.from - first) as usize * channels..(s.to - first) as usize * channels];
    let source_ear = Ear::new(f.rate, (spl + order.level.volume_db + down[0] + order.trim_db as f64 + order.a.output.pcm_trim_db as f64).clamp(40.0, 200.0));
    let kind = order.ask.check.as_deref().and_then(check::Kind::of).unwrap_or_else(|| check::like(&heard));
    let steps = source_ear.and_then(|e| check::steps(&e, inside, channels, f.bits, f.rate, kind)).ok_or("this passage is too soft for a test: choose another one")?;
    let mut versions: Vec<Vec<i32>> = words.into();
    for (i, step) in steps.iter().enumerate() {
        job.tell(0.88 + 0.04 * i as f64, "making the check")?;
        let source = Source { track, made: Some((first, check::made(&plain, channels, f.bits, f.rate, step.kind, step.size))) };
        versions.push(a.passage(&source, &s, down[0])?);
    }
    let report = ListeningReport {
        a: order.a.chosen(),
        from_s,
        to_s,
        looked_at,
        others,
        same,
        noise: spot(heard.noise, from_s),
        burst: spot(heard.burst, from_s),
        level: spot(heard.level, from_s),
        music_db: Some(heard_music.worst_db()).filter(|d| d.is_finite()),
        down_db: down,
        left_db: left,
        left_lu,
        late_us: lag as f64 / rate_hz as f64 * 1e6,
        dips: heard.blend.db > BLEND_DB,
        steps: steps.iter().map(|s| (s.kind.id().to_string(), s.size, s.over_db)).collect(),
        loud_spl: order.ask.loud_spl,
    };
    let (from, level_db) = (a.chain.place(s.from), order.level.volume_db as f32);
    let loud = Loud { gain_db: level_db, most_db: level_db.max(most_db).max(a.most_db) };
    let show = Show {
        parts: order.a.clone(),
        chain: Mutex::new(Some(a.chain)),
        versions,
        level_db,
        loud,
        item: order.item,
        from_s,
        from,
        frames,
        rate_hz,
        bits: order.a.output.bits,
        dips: report.dips,
    };
    Ok((show, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_leaves_nothing_out_and_says_how_much_it_saw() {
        assert_eq!(places(11, 6), [(0, 6), (5, 11)]);
        assert_eq!((places(12, 6), places(4, 6), places(0, 6)), (vec![(0, 6), (6, 12)], vec![(0, 4)], vec![(0, 0)]));
        let p = places(20, 6);
        assert_eq!(p, [(0, 6), (6, 12), (12, 18), (14, 20)]);
        for (looked, seen) in [([true; 4], 20.0), ([true, false, false, true], 12.0), ([false, false, true, true], 8.0)] {
            assert_eq!(share(&p, &looked, 20), seen / 20.0);
        }
    }

    #[test]
    fn the_search_comes_everywhere_once_and_soon() {
        for n in [1, 2, 3, 7, 50, 64] {
            let mut all: Vec<_> = spread(n).collect();
            let far = all.iter().take(4).any(|i| *i >= n / 2);
            all.sort();
            assert_eq!(all, (0..n).collect::<Vec<_>>());
            assert!(far);
        }
    }
}
