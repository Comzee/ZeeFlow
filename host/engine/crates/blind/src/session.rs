// SPDX-License-Identifier: MIT
//! One session: the check of ear and system, the rounds, the end.

use crate::limits::{Interval, Limits, Stop};
use crate::sealed::{Coins, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// "Is X version A or version B?"
    Abx,
    /// "Which of the two do you like better?" Neither has a name.
    Preference,
}

/// What a listener can press. A, B, X and Y in ABX (Y is the one that X is not) and in the check; One and Two in a preference test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    A,
    B,
    X,
    Y,
    One,
    Two,
}

/// What is to be heard then. Never shown before the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub task: Task,
    /// At most so many: one of [`Limits::lengths`].
    pub rounds: usize,
    /// Steps of the check, from an easy difference to a small one.
    pub steps: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// This step of the check, from 0.
    Control(usize),
    Rounds,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The test is over.
    Over,
    /// This phase has no such button.
    NoSuchButton,
    /// Nothing hidden was listened to in this round yet; in a preference test, not both.
    NotListened,
}

/// One answered round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// What X, or One, was.
    pub hidden: Side,
    /// ABX: what the listener said X was. Preference: what they liked better.
    pub said: Side,
    /// The caller's clock.
    pub at_s: f64,
}

/// How a step of the check went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Control {
    pub right: u32,
    pub rounds: u32,
    pub passed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Heard,
    NotHeard,
    PrefersA,
    PrefersB,
    NoPreference,
    /// The listener ended it before the plan did: it shows nothing either way.
    Unfinished,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub verdict: Verdict,
    /// Right answers; in a preference test, rounds in which A was liked better.
    pub right: u32,
    pub rounds: u32,
    /// The chance that somebody who only guesses does at least as well.
    pub luck: Option<f64>,
    /// The shares of right answers, or of votes for A, that fit.
    pub share: Option<Interval>,
    /// The hardest step of the check that was passed.
    pub control: Option<usize>,
    /// Wrong more often than luck allows: the difference may be heard and the names mixed up.
    pub swapped: bool,
}

impl Outcome {
    /// If every round was either heard or guessed: heard in at most (at least) this share of them.
    // SOURCE: public | docs/research/dsp/14-measurement-and-experiments/listening-statistics.md section 4
    pub fn heard_share(&self) -> Option<Interval> {
        self.share.map(|s| Interval { low: (2.0 * s.low - 1.0).max(0.0), high: (2.0 * s.high - 1.0).max(0.0) })
    }
    /// "Not heard" from somebody who did not hear a plain difference either.
    pub fn says_nothing(&self) -> bool {
        self.verdict == Verdict::Unfinished || matches!(self.verdict, Verdict::NotHeard | Verdict::NoPreference) && self.control.is_none()
    }
}

/// Most rounds of one step of the check.
pub const CONTROL_ROUNDS: usize = 9;

/// Five in a row at the start, or 8 of 9: somebody who guesses passes in 4.1 % of tries. Two wrong answers end the step.
fn control_end(right: u32, wrong: u32) -> Option<bool> {
    match (right, wrong) {
        (_, 2..) => Some(false),
        (5, 0) | (8, 1) => Some(true),
        _ => None,
    }
}

/// The chance to pass a step for a listener who is right in a share `p` of rounds.
pub fn control_pass_rate(p: f64) -> f64 {
    p.powi(5) + 5.0 * (1.0 - p) * p.powi(8)
}

pub struct Session {
    plan: Plan,
    limits: &'static Limits,
    key: Key,
    phase: Phase,
    checks: Vec<Control>,
    rounds: Vec<Round>,
    lead: i32,
    /// What was heard in this round: the first and the second of the two hidden ones.
    listened: [bool; 2],
    selected: Button,
    outcome: Option<Outcome>,
}

impl Session {
    /// The whole order is drawn here. `Err`: a length there is not, or no random numbers.
    pub fn new(plan: Plan, coins: &mut dyn Coins) -> Result<Session, String> {
        let limits = Limits::of(plan.rounds, plan.task == Task::Preference).ok_or_else(|| {
            format!("a test has {} rounds at most", Limits::lengths().map(|n| n.to_string()).collect::<Vec<_>>().join(", "))
        })?;
        let name = match plan.task {
            Task::Abx => "abx",
            Task::Preference => "preference",
        };
        let key = Key::draw(&format!("zeeflow listening test 1; {name}, {} rounds", plan.rounds), plan.steps, CONTROL_ROUNDS, plan.rounds, coins)
            .map_err(|_| "this computer gives no random numbers".to_string())?;
        let phase = if plan.steps > 0 { Phase::Control(0) } else { Phase::Rounds };
        let mut s = Session { checks: vec![Control::default(); plan.steps], plan, limits, key, phase, rounds: Vec::new(), lead: 0, listened: [false; 2], selected: Button::A, outcome: None };
        s.next_round();
        Ok(s)
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    pub fn limits(&self) -> &'static Limits {
        self.limits
    }
    /// The checksum of the order, to be shown before the first round.
    pub fn seal(&self) -> &str {
        self.key.seal()
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    /// The round being listened to, from 1, in this phase or this step.
    pub fn round(&self) -> usize {
        1 + match self.phase {
            Phase::Control(step) => self.checks[step].rounds as usize,
            Phase::Rounds => self.rounds.len(),
            Phase::Over => return self.rounds.len(),
        }
    }
    pub fn selected(&self) -> Button {
        self.selected
    }
    /// The steps of the check, which hide nothing.
    pub fn checks(&self) -> &[Control] {
        &self.checks
    }
    /// The answer would be taken now.
    pub fn may_answer(&self) -> bool {
        match (self.phase, self.plan.task) {
            (Phase::Over, _) => false,
            (Phase::Rounds, Task::Preference) => self.listened == [true; 2],
            _ => self.listened != [false; 2],
        }
    }

    fn named(&self) -> bool {
        self.phase != Phase::Rounds || self.plan.task == Task::Abx
    }
    /// What X, or One, is in this round.
    fn hidden(&self) -> bool {
        match self.phase {
            Phase::Control(step) => self.key.control[step][self.checks[step].rounds as usize],
            _ => self.key.rounds.get(self.rounds.len()).copied().unwrap_or(false),
        }
    }
    fn next_round(&mut self) {
        // From A, or from One, whatever was heard last.
        self.listened = [false; 2];
        self.selected = if self.named() { Button::A } else { Button::One };
    }

    /// What a button plays. That it was heard is another matter: [`Session::heard`].
    pub fn select(&mut self, button: Button) -> Result<Side, Refused> {
        if self.phase == Phase::Over {
            return Err(Refused::Over);
        }
        let known = match button {
            Button::A | Button::B | Button::X | Button::Y => self.named(),
            Button::One | Button::Two => !self.named(),
        };
        if !known {
            return Err(Refused::NoSuchButton);
        }
        self.selected = button;
        Ok(self.sounds())
    }
    /// What the button pressed last stands for has been played. Only this lets an answer count.
    pub fn heard(&mut self) {
        match self.selected {
            Button::X | Button::One => self.listened[0] = true,
            Button::Y | Button::Two => self.listened[1] = true,
            _ => {}
        }
    }
    /// What the button pressed last plays in this round.
    pub fn sounds(&self) -> Side {
        let hidden = self.hidden();
        let b = match self.selected {
            Button::A => false,
            Button::B => true,
            Button::X | Button::One => hidden,
            Button::Y | Button::Two => !hidden,
        };
        if b { Side::B } else { Side::A }
    }

    /// The answer of this round: A or B for what X is, One or Two for what is liked better. In the check it says at once whether it was
    /// right, `Some`; in the rounds never. Whether the test is over then, [`Session::phase`] tells.
    pub fn answer(&mut self, button: Button, at_s: f64) -> Result<Option<bool>, Refused> {
        let second = match (self.phase, self.named(), button) {
            (Phase::Over, ..) => return Err(Refused::Over),
            (_, true, Button::A) | (_, false, Button::One) => false,
            (_, true, Button::B) | (_, false, Button::Two) => true,
            _ => return Err(Refused::NoSuchButton),
        };
        if !self.may_answer() {
            return Err(Refused::NotListened);
        }
        let hidden = self.hidden();
        let side = |b: bool| if b { Side::B } else { Side::A };
        if let Phase::Control(step) = self.phase {
            let (c, right) = (&mut self.checks[step], second == hidden);
            c.rounds += 1;
            c.right += right as u32;
            if let Some(passed) = control_end(c.right, c.rounds - c.right) {
                c.passed = passed;
                self.phase = if passed && step + 1 < self.plan.steps { Phase::Control(step + 1) } else { Phase::Rounds };
            }
            self.next_round();
            return Ok(Some(right));
        }
        let said = match self.plan.task {
            Task::Abx => side(second),
            Task::Preference => side(second != hidden),
        };
        self.rounds.push(Round { hidden: side(hidden), said, at_s });
        self.lead += if self.counts(self.rounds.len() - 1) { 1 } else { -1 };
        match self.limits.stop(self.rounds.len(), self.lead) {
            Some(stop) => self.finish(Some(stop)),
            None => self.next_round(),
        }
        Ok(None)
    }

    /// A right answer; in a preference test, a vote for A.
    fn counts(&self, i: usize) -> bool {
        let r = &self.rounds[i];
        match self.plan.task {
            Task::Abx => r.said == r.hidden,
            Task::Preference => r.said == Side::A,
        }
    }

    /// On to the rounds, with the check as far as it came.
    pub fn leave_control(&mut self) {
        if let Phase::Control(_) = self.phase {
            self.phase = Phase::Rounds;
            self.next_round();
        }
    }

    /// The listener has had enough.
    pub fn end(&mut self) {
        if self.phase != Phase::Over {
            self.finish(None);
        }
    }

    fn finish(&mut self, stop: Option<Stop>) {
        let n = self.rounds.len();
        let verdict = match (stop, self.plan.task) {
            (None, _) => Verdict::Unfinished,
            (Some(Stop::Heard), Task::Abx) => Verdict::Heard,
            (Some(_), Task::Abx) => Verdict::NotHeard,
            (Some(Stop::Heard), Task::Preference) => Verdict::PrefersA,
            (Some(Stop::Other), Task::Preference) => Verdict::PrefersB,
            (Some(Stop::Nothing), Task::Preference) => Verdict::NoPreference,
        };
        let share = stop.map(|s| self.limits.interval(n, self.lead, s));
        self.outcome = Some(Outcome {
            verdict,
            right: (0..n).filter(|i| self.counts(*i)).count() as u32,
            rounds: n as u32,
            luck: stop.map(|s| self.limits.luck(n, self.lead, s)),
            share,
            control: self.checks.iter().rposition(|c| c.passed),
            swapped: self.plan.task == Task::Abx && share.is_some_and(|s| s.high < 0.5),
        });
        self.phase = Phase::Over;
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }
    /// Once all is over: every round, and the text whose checksum the seal is.
    pub fn opened(&self) -> Option<(&[Round], &str)> {
        self.outcome.as_ref().map(|_| (&self.rounds[..], self.key.text()))
    }
}
