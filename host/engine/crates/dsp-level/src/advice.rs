// SPDX-License-Identifier: MIT
//! How much room to leave, from how far real music goes over full scale between its samples.

use dsp_api::Phase;
use crate::loudness::Peak;

/// Share of tracks (0 to 1) that still go over full scale at a volume of `-room_db`, behind a linear-phase filter.
/// One library of 1243 tracks, so take it as "about": at 0 dB the true figure for such music lies between 0.42 and 0.64.
pub fn share_over(room_db: f64) -> f64 {
    const TABLE: [(f64, f64); 6] = [(0.0, 0.537), (0.5, 0.260), (1.0, 0.140), (2.0, 0.037), (3.0, 0.010), (4.83, 0.0)];
    let Some(i) = TABLE.iter().position(|&(db, _)| room_db < db) else { return 0.0 };
    if i == 0 { return TABLE[0].1; }
    let ((a, ya), (b, yb)) = (TABLE[i - 1], TABLE[i]);
    ya + (yb - ya) * (room_db - a) / (b - a)
}

/// What stands between the file and the limiter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chain {
    pub phase: Phase,
    /// The largest gain of any equaliser or correction filter, 0 if none boosts.
    pub boost_db: f64,
}

impl Chain {
    /// Room this chain needs on top of the peak of the file. 99 of 100 tracks need less.
    pub fn extra_db(&self) -> f64 {
        let phase = match self.phase { Phase::Linear => 0.0, Phase::Intermediate => 1.3, Phase::Minimum => 2.4 };
        phase + self.boost_db.max(0.0)
    }
}

/// The highest volume in dB that keeps the limiter out, or very nearly so when no peak is known.
pub fn highest_volume_db(peak: Option<Peak>, chain: &Chain) -> f64 {
    // With no peak known, 3 dB: about 1 % of tracks still go over (`share_over`).
    let room = peak.map_or(3.0, |p| p.room_db());
    (-room - chain.extra_db()).min(0.0)
}

/// The volume to go on with after the limiter has acted: down by just what it had to take away, to the next 0.1 dB.
pub fn volume_after_limiting_db(volume_db: f64, deepest_db: f64) -> f64 { ((volume_db - deepest_db) * 10.0).floor() / 10.0 }
