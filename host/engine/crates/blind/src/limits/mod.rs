// SPDX-License-Identifier: MIT
//! When a test ends, and exactly what that means.
//!
//! The lead is right minus wrong answers. After every round it is held against two limits: from the upper one on the difference is "heard",
//! down to the lower one the test gives up. Between them it goes on, to a last round that was fixed before. Looking after every round is no
//! cheating here, because the limits were made for it: a guesser reaches the upper one in at most 5 % of tests, all looks together.
//!
//! All figures come from the same walk over (rounds, lead), without approximation and without simulation.

mod tables;

/// No such limit in this round.
pub const NEVER: i32 = 1_000_000;

/// How often a wrong claim is allowed, in this program everywhere.
pub const ALPHA: f64 = 0.05;

/// One length of test. Entry 0 is for the first round.
#[derive(Debug)]
pub struct Limits {
    pub rounds: usize,
    /// Two versions without names: the lead may go either way, and both ways count.
    pub preference: bool,
    heard: &'static [i32],
    nothing: &'static [i32],
}

/// Why a test ended by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The lead is high enough. In a preference test: for the first of the two.
    Heard,
    /// Only in a preference test: for the second.
    Other,
    Nothing,
}

/// What a listener who is right in a share `p` of rounds comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub heard: f64,
    pub other: f64,
    pub mean_rounds: f64,
}

/// The shares of right answers that fit what happened: outside of it on either side lies the truth in at most 5 % of tests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

impl Limits {
    /// The lengths there are: 16, 25, 40 and 60 rounds at most.
    pub fn of(rounds: usize, preference: bool) -> Option<&'static Limits> {
        tables::TABLES.iter().find(|l| l.rounds == rounds && l.preference == preference)
    }
    pub fn lengths() -> impl Iterator<Item = usize> {
        tables::TABLES.iter().filter(|l| !l.preference).map(|l| l.rounds)
    }

    /// Whether the test is over after `n` rounds (from 1) with this lead.
    pub fn stop(&self, n: usize, lead: i32) -> Option<Stop> {
        let i = n.clamp(1, self.rounds) - 1;
        let small = if self.preference { lead.abs() } else { lead };
        if lead >= self.heard[i] {
            Some(Stop::Heard)
        } else if self.preference && lead <= -self.heard[i] {
            Some(Stop::Other)
        } else if small <= self.nothing[i] || n >= self.rounds {
            Some(Stop::Nothing)
        } else {
            None
        }
    }

    /// Every way the test can end, with its chance for a listener who is right in a share `p` of rounds.
    fn ends(&self, p: f64) -> Vec<(usize, i32, Stop, f64)> {
        let mut now = vec![(0i32, 1.0f64)];
        let mut ends = Vec::new();
        for n in 1..=self.rounds {
            let mut next: Vec<(i32, f64)> = Vec::with_capacity(now.len() + 1);
            for &(lead, q) in &now {
                for (to, q) in [(lead - 1, q * (1.0 - p)), (lead + 1, q * p)] {
                    match next.last_mut() {
                        Some(last) if last.0 == to => last.1 += q,
                        _ => next.push((to, q)),
                    }
                }
            }
            now.clear();
            for (lead, q) in next {
                match self.stop(n, lead) {
                    Some(s) => ends.push((n, lead, s, q)),
                    None => now.push((lead, q)),
                }
            }
        }
        ends
    }

    pub fn rates(&self, p: f64) -> Rates {
        let mut r = Rates { heard: 0.0, other: 0.0, mean_rounds: 0.0 };
        for (n, _, stop, q) in self.ends(p) {
            r.mean_rounds += n as f64 * q;
            match stop {
                Stop::Heard => r.heard += q,
                Stop::Other => r.other += q,
                Stop::Nothing => {}
            }
        }
        r
    }

    /// The share of right answers from which on the test says "heard" in `power` of cases.
    pub fn finds(&self, power: f64) -> f64 {
        solve(|p| self.rates(p).heard - power)
    }

    /// The order of evidence: a sooner "heard" is stronger, so is a later "nothing"; in a preference the lead per round decides between the two.
    // SOURCE: common | stage-wise ordering for tests that may end early (Armitage 1957)
    fn rank(&self, n: usize, lead: i32, stop: Stop) -> (i32, f64, i32) {
        match stop {
            Stop::Other => (0, n as f64, 0),
            Stop::Nothing if self.preference => (1, lead as f64 / n as f64, n as i32 * lead.signum()),
            Stop::Nothing => (1, n as f64, lead),
            Stop::Heard => (2, -(n as f64), lead),
        }
    }

    /// What an end after `n` rounds with this lead leaves possible.
    pub fn interval(&self, n: usize, lead: i32, stop: Stop) -> Interval {
        let here = self.rank(n, lead, stop);
        let sum = |p: f64, keep: &dyn Fn((i32, f64, i32)) -> bool| self.ends(p).iter().filter(|e| keep(self.rank(e.0, e.1, e.2))).map(|e| e.3).sum::<f64>();
        Interval {
            // As much evidence or more, or as little or less, would be a matter of 5 %.
            low: solve(|p| sum(p, &|r| r >= here) - ALPHA),
            high: solve(|p| ALPHA - sum(p, &|r| r <= here)),
        }
    }

    /// The chance that a guesser does at least as well. In a preference test, in either direction.
    pub fn luck(&self, n: usize, lead: i32, stop: Stop) -> f64 {
        let ends = self.ends(0.5);
        let more = |lead: i32, stop: Stop| {
            let here = self.rank(n, lead, stop);
            ends.iter().filter(|e| self.rank(e.0, e.1, e.2) >= here).map(|e| e.3).sum::<f64>()
        };
        if !self.preference {
            return more(lead, stop);
        }
        (2.0 * more(lead.abs(), if stop == Stop::Other { Stop::Heard } else { stop })).min(1.0)
    }
}

/// Where a function that rises over 0 to 1 passes zero.
fn solve(f: impl Fn(f64) -> f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..26 {
        let mid = (low + high) / 2.0;
        if f(mid) < 0.0 { low = mid } else { high = mid }
    }
    (low + high) / 2.0
}
