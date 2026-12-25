// SPDX-License-Identifier: MIT
//! An engine without audio and without a network: a clock that only moves when the test calls [`FakeEngine::advance`], tracks the
//! test names, and one planted fault at a time for the safety tests.

use crate::engine::*;

/// A way in which an engine can be broken. The control layer must stay safe with each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// `mute_and_retire` answers Ok and leaves the output enabled.
    MuteKeepsOutput,
    /// `mute_and_retire` does not move the work generation on.
    MuteKeepsGeneration,
    /// `load_profile` keeps the old gain.
    ProfileKeepsGain,
    /// `load_profile` only starts a ramp to the level.
    ProfileRamps,
    /// `load_profile` enables the output itself.
    ProfileEnables,
    /// `enable_endpoint` fails.
    EnableFails,
    /// `enable_endpoint` jumps to 0 dB.
    EnableRaises,
    /// `set_volume` answers Ok and changes nothing.
    VolumeIgnored,
}

/// How a fake track behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Track {
    /// Loads and lasts this many seconds.
    Plays(f64),
    Fails(PlayErrorCode),
}

pub struct FakeEngine {
    limits: Vec<OutputLimits>,
    output: Option<Output>,
    profile: Output,
    gain: Gain,
    /// With `ramps`: the highest level asked for since the clock moved.
    coming_db: f32,
    generation: u64,
    items: Vec<Item>,
    /// Rows of `items` by id: the current one may be gone after a stop.
    current: Option<ItemId>,
    state: State,
    /// While loading: play when loaded.
    then_play: bool,
    position_s: f64,
    play_serial: u64,
    last_error: Option<PlayError>,
    tracks: Vec<(String, Track)>,
    /// Addresses that are not in `tracks` play for this long; `None`: fetching them fails.
    pub unknown_plays: Option<f64>,
    /// A start stays `Loading` until [`FakeEngine::finish_load`]. Off: it plays at once.
    pub slow_loads: bool,
    /// A new level is applied only at the next `advance`.
    pub ramps: bool,
    /// Bass and treble are louder than any guard, until the next `advance`.
    pub boosted: bool,
    /// What `set_ceiling` said last, for each output.
    pub ceiling_db: Vec<f32>,
    /// The next row is already on its way out: changing it is `TooLate`.
    pub next_committed: bool,
    pub fault: Option<Fault>,
    /// The highest gain each output played at (an output that never played: -infinity).
    pub peak_db: Vec<f32>,
    /// Per output: its target plays from its memory.
    pub preload: Vec<bool>,
    /// Per output: what its target still plays after a stop.
    left: Vec<Option<PlaysOn>>,
    /// Per output.
    dsp: Vec<Dsp>,
    /// The listening test: seconds since it was asked for, of which the preparation takes one, and the version heard.
    listening: Option<(f64, Compare)>,
    pub sound: Option<usize>,
    /// What is asked for in a listening test does not come out yet.
    pub sound_waits: bool,
    versions_gone: bool,
}

const FAR: &str = "this output's target plays from its memory: stop first";

/// The fake's options: (kind, id, name, summary, cost, share of a core). The first of a kind is the default and the recommended one.
const OPTIONS: [(DspKind, &str, &str, &str, Cost, Option<f32>); 13] = [
    (DspKind::Filter1x, "kaiser-long", "Long", "Reaches closest to the edge of the band; the start takes longer.", Cost::High, Some(0.4)),
    (DspKind::Filter1x, "kaiser", "Short", "Starts at once; a gentler edge.", Cost::Low, Some(0.1)),
    (DspKind::Filter1x, "kaiser-huge", "Huge", "A million taps.", Cost::Extreme, Some(1.7)),
    (DspKind::FilterHires, "kaiser", "Short", "Starts at once.", Cost::Low, None),
    (DspKind::FilterHires, "none", "None", "The samples as they are; the DAC does the filtering.", Cost::Low, Some(0.0)),
    (DspKind::Shaper, "shaped", "Noise shaper", "Moves the noise above hearing; needs a high rate.", Cost::Medium, None),
    (DspKind::Shaper, "tpdf", "Plain dither", "Works at any rate; a little more noise.", Cost::Low, None),
    (DspKind::Rate, "own-family", "Own family", "44.1 kHz becomes 705.6, 48 becomes 768.", Cost::Low, None),
    (DspKind::Rate, "all-48k", "Always 48 kHz times", "One rate for all music.", Cost::Low, None),
    (DspKind::Format, "pcm192", "PCM up to 192 kHz", "Every DAC takes it.", Cost::Low, None),
    (DspKind::Format, "pcm384", "PCM up to 384 kHz", "More room for the shaper.", Cost::Medium, None),
    (DspKind::Format, "pcm768", "PCM up to 768 kHz", "The most room; the most work.", Cost::High, None),
    (DspKind::Format, "source", "As in the file", "No upsampling.", Cost::Low, None),
];

/// The rates of this output, less what the option cannot do.
fn rates(o: Output, id: &str) -> Vec<u32> {
    let highest = match id {
        "pcm192" => 192_000,
        "pcm384" => 384_000,
        _ if o.index() == 1 => 192_000,
        _ => 768_000,
    };
    let lowest = if id == "shaped" { 176_400 } else { 44_100 };
    [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000].into_iter().filter(|r| (lowest..=highest).contains(r)).collect()
}

fn refused(o: Output, id: &str) -> Option<String> {
    match id {
        "kaiser-huge" => Some("needs more than one processor core".into()),
        "pcm384" | "pcm768" if o.index() == 1 => Some("this output takes 192 kHz at most".into()),
        _ => None,
    }
}

impl FakeEngine {
    pub fn new(limits: Vec<OutputLimits>) -> FakeEngine {
        FakeEngine {
            peak_db: vec![f32::NEG_INFINITY; limits.len()],
            preload: vec![false; limits.len()],
            boosted: false,
            ceiling_db: limits.iter().map(|l| l.max_db()).collect(),
            left: vec![None; limits.len()],
            dsp: limits.iter().map(|_| Dsp { chosen: DspKind::ALL.into_iter().filter_map(|k| OPTIONS.iter().find(|x| x.0 == k)).map(|x| (x.0, Id::new(x.1).unwrap())).collect(), pending: false }).collect(),
            listening: None,
            sound: None,
            sound_waits: false,
            versions_gone: false,
            limits,
            output: None,
            profile: Output(0),
            gain: Gain { applied_db: 0.0, target_db: 0.0 },
            coming_db: f32::NEG_INFINITY,
            generation: 0,
            items: Vec::new(),
            current: None,
            state: State::Stopped,
            then_play: true,
            position_s: 0.0,
            play_serial: 0,
            last_error: None,
            tracks: Vec::new(),
            unknown_plays: None,
            slow_loads: false,
            ramps: false,
            next_committed: false,
            fault: None,
        }
    }

    pub fn track(&mut self, url: &str, t: Track) {
        self.tracks.retain(|(u, _)| u != url);
        self.tracks.push((url.into(), t));
    }

    /// Every listed address that contains `word` is this track.
    pub fn fail_addresses_with(&mut self, word: &str, t: Track) {
        let found: Vec<String> = self.items.iter().filter(|i| i.url.contains(word)).map(|i| i.url.clone()).collect();
        found.iter().for_each(|u| self.track(u, t));
    }

    fn row(&self, id: ItemId) -> Option<usize> {
        self.items.iter().position(|i| i.item_id == id)
    }

    fn look(&self, item: &Item) -> Track {
        let known = self.tracks.iter().find(|(u, _)| *u == item.url).map(|t| t.1);
        known.or(self.unknown_plays.map(|s| Track::Plays(item.duration_s.unwrap_or(s)))).unwrap_or(Track::Fails(PlayErrorCode::FetchFailed))
    }

    fn length(&self) -> Option<f64> {
        match self.look(&self.items[self.row(self.current?)?]) {
            Track::Plays(s) => Some(s),
            Track::Fails(_) => None,
        }
    }

    /// The active output's target has its own copy of what plays or loads.
    fn far(&self) -> bool {
        self.state != State::Stopped && self.output.is_some_and(|o| self.preload[o.index()])
    }

    /// The play is over for the host; a target that plays from its memory goes on.
    fn let_go(&mut self) {
        if let Some(o) = self.output.filter(|_| self.far() && self.state == State::Playing) {
            self.left[o.index()] = self.plays_on(o);
        }
    }

    fn begin(&mut self, s: Start) {
        self.sound = None;
        self.versions_gone |= self.listening().stage == ListeningStage::Ready;
        self.let_go();
        self.current = Some(s.item_id);
        self.position_s = s.position_s;
        self.then_play = s.play;
        self.play_serial += 1;
        self.choice_heard();
        self.last_error = None;
        self.next_committed = false;
        self.state = State::Loading;
        if !self.slow_loads {
            self.finish_load();
        }
    }

    /// The load under way ends: the track plays, or the play fails.
    pub fn finish_load(&mut self) {
        let Some(row) = self.current.and_then(|c| self.row(c)).filter(|_| self.state == State::Loading) else { return };
        if self.far() && !self.then_play {
            return;
        }
        if self.output.is_some_and(|o| self.left[o.index()].is_some()) {
            return self.fail(PlayErrorCode::OutOfReach);
        }
        match self.look(&self.items[row]) {
            Track::Plays(_) => self.state = if self.then_play { State::Playing } else { State::Paused },
            Track::Fails(code) => self.fail(code),
        }
        self.observe();
    }

    /// The play ends with an error: a load that failed, an output that was lost.
    pub fn fail(&mut self, code: PlayErrorCode) {
        self.state = State::Stopped;
        self.position_s = 0.0;
        self.last_error = Some(PlayError { code, detail: "the fake was told to fail".into(), item_id: self.current, play_serial: self.play_serial });
    }

    /// The next samples are late, or there again.
    pub fn starve(&mut self, dry: bool) {
        match self.state {
            State::Playing if dry => self.state = State::Waiting,
            State::Waiting if !dry => self.state = State::Playing,
            _ => {}
        }
    }

    /// A track begins: with the present choice.
    fn choice_heard(&mut self) {
        self.dsp.iter_mut().for_each(|d| d.pending = false);
    }

    fn observe(&mut self) {
        if let (Some(o), State::Playing) = (self.output, self.state) {
            let p = &mut self.peak_db[o.index()];
            *p = p.max(self.gain.applied_db);
        }
    }

    /// Moves the clock. A track that ends runs into the next one; after the last the engine is stopped.
    pub fn advance(&mut self, seconds: f64) {
        self.observe();
        self.gain.applied_db = self.gain.target_db;
        self.coming_db = f32::NEG_INFINITY;
        self.boosted = false;
        self.observe();
        if let Some((since, _)) = &mut self.listening {
            *since += seconds;
        }
        if self.sound.is_some() {
            return; // Round and round.
        }
        for left in &mut self.left {
            *left = left.map(|p| PlaysOn { left_s: p.left_s - seconds, ..p }).filter(|p| p.left_s > 0.0);
        }
        if self.state != State::Playing {
            return;
        }
        self.position_s += seconds;
        while let (State::Playing, Some(length)) = (self.state, self.length()) {
            if self.position_s < length {
                return;
            }
            self.next_committed = false;
            let next = self.current.and_then(|c| self.row(c)).and_then(|r| self.items.get(r + 1)).cloned();
            let Some(next) = next else {
                self.state = State::Stopped;
                self.position_s = 0.0;
                return;
            };
            match self.look(&next) {
                Track::Plays(_) => {
                    self.position_s -= length;
                    self.current = Some(next.item_id);
                    self.play_serial += 1;
                    self.choice_heard();
                }
                Track::Fails(code) => {
                    self.play_serial += 1;
                    self.current = Some(next.item_id);
                    self.fail(code);
                }
            }
        }
    }
}

impl Engine for FakeEngine {
    fn capabilities(&self) -> Capabilities {
        Capabilities { formats: vec!["audio/flac".into()], max_queue_items: 256, max_track_bytes: Some(768 << 20), features: vec!["trim".into(), "whole_track_in_ram".into(), "listening_test".into()] }
    }

    fn status(&self) -> Status {
        let running = matches!(self.state, State::Playing | State::Paused | State::Waiting);
        let row = self.current.and_then(|c| self.row(c));
        let loads = (0..self.items.len()).map(|i| match (row, self.state) {
            (Some(r), State::Loading) if r == i => Load::Loading,
            (Some(r), _) if running && (r == i || r + 1 == i) => match self.look(&self.items[i]) {
                Track::Plays(_) => Load::Ready,
                Track::Fails(_) => Load::Failed,
            },
            _ => Load::None,
        });
        Status {
            state: self.state,
            play_serial: self.play_serial,
            current: self.current,
            position_s: if self.state == State::Stopped { 0.0 } else { self.position_s },
            duration_s: if running { self.length() } else { None },
            source: running.then_some(Format { rate_hz: 44_100, bits: 16, channels: 2 }),
            output_rate_hz: running.then_some(705_600),
            underruns: 0,
            loads: loads.collect(),
            last_error: self.last_error.clone(),
        }
    }

    fn set_queue(&mut self, items: &[Item], start: Option<Start>) -> Result<(), EngineError> {
        if let Some(bad) = items.iter().find(|i| !i.url.starts_with("http://") || i.url.contains('@')) {
            return Err(EngineError::UrlNotAllowed(bad.item_id));
        }
        let place = |id: ItemId| items.iter().position(|i| i.item_id == id);
        match start {
            Some(s) if place(s.item_id).is_none() => return Err(EngineError::NoSuchItem),
            Some(_) if self.output.is_none() => return Err(EngineError::OutputUnavailable("muted")),
            None if self.state != State::Stopped => {
                let row = self.current.and_then(place).ok_or(EngineError::CurrentMissing)?;
                let held = self.current.and_then(|c| self.row(c)).and_then(|r| self.items.get(r + 1)).map(|i| i.item_id);
                if self.next_committed && held != items.get(row + 1).map(|i| i.item_id) {
                    return Err(EngineError::TooLate);
                }
            }
            None => self.current = self.current.filter(|c| place(*c).is_some()),
            _ => {}
        }
        self.items = items.to_vec();
        if let Some(s) = start {
            self.begin(s);
        }
        Ok(())
    }

    fn start(&mut self, start: Start) -> Result<(), EngineError> {
        if self.output.is_none() {
            return Err(EngineError::OutputUnavailable("muted"));
        }
        self.row(start.item_id).ok_or(EngineError::NoSuchItem)?;
        self.begin(start);
        Ok(())
    }

    fn resume(&mut self) -> Result<(), EngineError> {
        match self.state {
            State::Paused => self.state = State::Playing,
            State::Loading => self.then_play = true,
            State::Playing | State::Waiting => {}
            State::Stopped => {
                let item_id = self.current.filter(|c| self.row(*c).is_some()).ok_or(EngineError::NoSuchItem)?;
                return self.start(Start { item_id, position_s: 0.0, play: true });
            }
        }
        Ok(())
    }

    fn preloads(&self, output: Output) -> bool {
        self.preload[output.index()]
    }

    fn plays_on(&self, output: Output) -> Option<PlaysOn> {
        if self.output == Some(output) && self.far() && self.state == State::Playing {
            return Some(PlaysOn { left_s: self.length()? - self.position_s, level_db: self.gain.applied_db });
        }
        self.left[output.index()]
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        if self.far() {
            return Err(EngineError::OutOfReach(FAR));
        }
        match self.state {
            State::Playing | State::Waiting => self.state = State::Paused,
            State::Loading => self.then_play = false,
            State::Paused | State::Stopped => {}
        }
        Ok(())
    }

    fn seek(&mut self, item_id: ItemId, position_s: f64) -> Result<(), EngineError> {
        if self.current != Some(item_id) || self.state == State::Stopped {
            return Err(EngineError::NotCurrent);
        }
        if self.far() && self.state == State::Playing {
            return Err(EngineError::OutOfReach(FAR));
        }
        self.position_s = position_s.min(self.length().unwrap_or(position_s));
        Ok(())
    }

    fn dsp_options(&self, output: Output) -> Vec<(DspKind, Vec<DspOption>)> {
        let of = |kind| {
            let list = OPTIONS.iter().filter(|x| x.0 == kind).enumerate();
            let list = list.map(|(i, (_, id, name, summary, cost, cpu_share))| DspOption {
                id: Id::new(id).unwrap(),
                name: name.to_string(),
                summary: summary.to_string(),
                group: "Made up".into(),
                rates_hz: rates(output, id),
                cost: *cost,
                cpu_share: *cpu_share,
                cpu_share_here: *id == "kaiser",
                recommended: i == 0,
                refused: refused(output, id),
            });
            (kind, list.collect::<Vec<_>>())
        };
        DspKind::ALL.into_iter().map(of).filter(|(_, l)| !l.is_empty()).collect()
    }

    fn dsp(&self, output: Output) -> Dsp {
        self.dsp[output.index()].clone()
    }

    fn set_dsp(&mut self, output: Output, choose: &[(DspKind, Id)], when: Apply) -> Result<(), EngineError> {
        let mut new = self.dsp(output);
        for (kind, id) in choose {
            if !OPTIONS.iter().any(|x| x.0 == *kind && x.1 == id.as_str()) {
                return Err(EngineError::NoSuchOption(*kind));
            }
            if let Some(why) = refused(output, id.as_str()) {
                return Err(EngineError::OptionRefused(why));
            }
            new.chosen.iter_mut().filter(|c| c.0 == *kind).for_each(|c| c.1 = *id);
        }
        let has = |id: &str| new.chosen.iter().any(|c| c.1.as_str() == id);
        if has("shaped") && has("source") {
            return Err(EngineError::OptionRefused("the noise shaper needs a higher rate than the file's".into()));
        }
        let sounding = self.output == Some(output) && self.state != State::Stopped;
        if sounding && when == Apply::Now && self.far() && self.state == State::Playing {
            return Err(EngineError::OutOfReach(FAR));
        }
        new.pending = sounding && when == Apply::NextTrack && (new.pending || new.chosen != self.dsp[output.index()].chosen);
        self.dsp[output.index()] = new;
        Ok(())
    }

    fn listening_parts(&self) -> ListeningParts {
        ListeningParts { leave_out: vec![("room".into(), "Room correction".into())], limiters: vec![("limiter-quick".into(), "Quick limiter".into())] }
    }
    fn listening_prepare(&mut self, ask: Compare) -> Result<(), EngineError> {
        if self.state == State::Stopped {
            return Err(EngineError::OutOfReach("play the track that the test is to be made with first"));
        }
        if ask.leave_out.iter().any(|n| n != "room") {
            return Err(EngineError::OptionRefused("there is no such process to leave out".into()));
        }
        (self.listening, self.sound, self.versions_gone) = (Some((0.0, ask)), None, false);
        Ok(())
    }
    fn listening(&self) -> Listening {
        let Some((since, ask)) = &self.listening else { return Listening::default() };
        if *since < 1.0 {
            return Listening { stage: ListeningStage::Preparing(*since, "making version A"), report: None };
        }
        let (from_s, to_s) = ask.passage.unwrap_or((30.0, 30.0 + ask.length_s));
        let same = ask.choose.is_empty() && ask.leave_out.is_empty() && ask.limiter.is_none() && ask.volume_db == 0.0;
        let spot = |db| (!same).then_some((db, 3000.0, from_s + 1.0));
        let report = ListeningReport {
            a: self.dsp[self.profile.index()].chosen.clone(),
            from_s,
            to_s,
            looked_at: ask.passage.is_none().then_some(1.0),
            others: if ask.passage.is_none() { vec![(60.0, -3.5)] } else { Vec::new() },
            same,
            noise: spot(-4.0),
            burst: spot(-9.0),
            level: spot(-1.5),
            music_db: spot(-1.5).map(|s| s.0),
            down_db: [0.0, -0.1],
            left_db: 0.004,
            left_lu: Some(-0.03),
            late_us: 0.0,
            dips: false,
            steps: vec![("level".into(), 2.0, 20.0), ("level".into(), 0.7, 11.0), ("level".into(), 0.3, 3.6)],
            loud_spl: ask.loud_spl,
        };
        let stage = if self.sound.is_some() { ListeningStage::Playing } else if self.versions_gone { ListeningStage::LetGo } else { ListeningStage::Ready };
        Listening { stage, report: Some(std::sync::Arc::new(report)) }
    }
    fn listening_play(&mut self, version: usize) -> Result<(), EngineError> {
        if std::mem::take(&mut self.versions_gone) {
            self.listening.as_mut().expect("versions").0 = 0.0;
            self.state = State::Paused;
            return Err(EngineError::OutOfReach("the two versions are being made again"));
        }
        if self.listening().stage != ListeningStage::Ready && self.sound.is_none() {
            return Err(EngineError::OutOfReach("no listening test is prepared"));
        }
        (self.sound, self.state) = (Some(version), State::Playing);
        Ok(())
    }
    fn listening_sound(&mut self, version: usize) -> Result<(), EngineError> {
        if self.sound.is_none() || version > 4 {
            return Err(EngineError::OutOfReach("no listening test runs"));
        }
        self.sound = Some(version);
        Ok(())
    }
    fn listening_heard(&self) -> bool {
        self.sound.is_some() && self.state == State::Playing && !self.sound_waits
    }
    fn listening_end(&mut self) {
        if self.sound.is_some() {
            self.state = State::Paused;
        }
        (self.listening, self.sound) = (None, None);
    }

    fn stop(&mut self) {
        self.sound = None;
        self.let_go();
        self.choice_heard();
        self.state = State::Stopped;
        self.position_s = 0.0;
        self.next_committed = false;
    }

    fn gain(&self) -> Gain {
        self.gain
    }

    fn loudest_db(&self) -> f32 {
        self.gain.applied_db.max(self.gain.target_db).max(self.coming_db)
    }

    fn set_volume(&mut self, level: Level) -> Result<(), EngineError> {
        let l = &self.limits[self.profile.index()];
        assert!(l.min_db() <= level.db() && level.db() <= l.max_db(), "the control layer sent {level:?}");
        if self.far() {
            return Err(EngineError::OutOfReach(FAR));
        }
        if self.fault != Some(Fault::VolumeIgnored) {
            self.gain.target_db = level.db();
            if self.ramps {
                self.coming_db = self.coming_db.max(level.db());
            } else {
                self.gain.applied_db = level.db();
            }
        }
        self.observe();
        Ok(())
    }

    fn set_ceiling(&mut self, output: Output, ceiling_db: f32) -> bool {
        self.ceiling_db[output.index()] = ceiling_db;
        !self.boosted || self.output != Some(output)
    }

    fn output(&self) -> Option<Output> {
        self.output
    }

    fn work_generation(&self) -> u64 {
        self.generation
    }

    fn mute_and_retire(&mut self) -> Result<(), EngineError> {
        self.stop();
        self.coming_db = f32::NEG_INFINITY;
        if self.fault != Some(Fault::MuteKeepsOutput) {
            self.output = None;
        }
        if self.fault != Some(Fault::MuteKeepsGeneration) {
            self.generation += 1;
        }
        Ok(())
    }

    fn load_profile(&mut self, output: Output, level: Level) -> Result<(), EngineError> {
        self.profile = output;
        match self.fault {
            Some(Fault::ProfileKeepsGain) => {}
            Some(Fault::ProfileRamps) => self.gain.target_db = level.db(),
            _ => self.gain = Gain { applied_db: level.db(), target_db: level.db() },
        }
        if self.fault == Some(Fault::ProfileEnables) {
            self.output = Some(output);
        }
        Ok(())
    }

    fn enable_endpoint(&mut self, permit: EndpointPermit) -> Result<(), EngineError> {
        let at = Gain { applied_db: permit.level().db(), target_db: permit.level().db() };
        if permit.generation() != self.generation || permit.output() != self.profile || self.gain != at || self.fault == Some(Fault::EnableFails) {
            return Err(EngineError::OutputUnavailable("refused"));
        }
        self.output = Some(permit.output());
        if self.fault == Some(Fault::EnableRaises) {
            self.gain = Gain { applied_db: 0.0, target_db: 0.0 };
        }
        Ok(())
    }
}
