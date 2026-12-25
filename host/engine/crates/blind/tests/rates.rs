// SPDX-License-Identifier: MIT
//! The promises about chance: computed exactly, and held against simulated listeners who run the real session.

use engine_blind::*;

/// A generator of its own, so that a run can be repeated. SOURCE: public | splitmix64, S. Vigna, public domain, https://prng.di.unimi.it/splitmix64.c
struct Dice(u64);
impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}
impl Coins for Dice {
    fn flip(&mut self) -> std::io::Result<bool> {
        Ok(self.unit() < 0.5)
    }
}

fn plan(task: Task, rounds: usize, steps: usize) -> Plan {
    Plan { task, rounds, steps }
}

/// Pressed and played.
fn hear(s: &mut Session, button: Button) -> Side {
    let side = s.select(button).unwrap();
    s.heard();
    side
}

/// Somebody who knows what X is in a share `p` of rounds, and answers the rest wrong. For a preference: who likes A better in that share.
fn listen(s: &mut Session, p: f64, dice: &mut Dice) {
    while s.phase() != Phase::Over {
        let sure = dice.unit() < p;
        let named = s.phase() != Phase::Rounds || s.plan().task == Task::Abx;
        let answer = if named {
            let x = hear(s, Button::X);
            if (x == Side::B) == sure { Button::B } else { Button::A }
        } else {
            let one = hear(s, Button::One);
            hear(s, Button::Two);
            if (one == Side::A) == sure { Button::One } else { Button::Two }
        };
        s.answer(answer, 0.0).unwrap();
    }
}

#[test]
fn a_guesser_is_told_heard_in_five_of_a_hundred_at_most() {
    for rounds in Limits::lengths() {
        for preference in [false, true] {
            let l = Limits::of(rounds, preference).unwrap();
            let r = l.rates(0.5);
            assert!(r.heard + r.other <= 0.05 && r.heard + r.other > 0.04, "{rounds} {preference}: {r:?}");
            // And nobody who is worse than that.
            if !preference {
                assert!((0..50).all(|i| l.rates(i as f64 / 100.0).heard <= r.heard));
            } else {
                assert!((r.heard - r.other).abs() < 1e-12);
            }
        }
    }
}

/// The two figures of the page, and that the simulated sessions keep them: 20,000 each.
#[test]
fn simulated_listeners_get_the_promised_verdicts() {
    let mut dice = Dice(1);
    const SESSIONS: u32 = 20_000;
    for (rounds, power) in [(25, 0.50), (40, 0.77), (60, 0.91)] {
        for (p, at_least, at_most) in [(0.5, 0.04, 0.05), (0.7, power - 0.01, 1.0)] {
            let promised = Limits::of(rounds, false).unwrap().rates(p);
            assert!((at_least..=at_most).contains(&promised.heard), "{rounds} rounds, {p}: {promised:?}");
            let (mut heard, mut taken) = (0, 0);
            for _ in 0..SESSIONS {
                let mut s = Session::new(plan(Task::Abx, rounds, 0), &mut dice).unwrap();
                listen(&mut s, p, &mut dice);
                let o = s.outcome().unwrap();
                heard += (o.verdict == Verdict::Heard) as u32;
                taken += o.rounds;
            }
            let (rate, mean) = (heard as f64 / SESSIONS as f64, taken as f64 / SESSIONS as f64);
            let spread = (promised.heard * (1.0 - promised.heard) / SESSIONS as f64).sqrt();
            assert!((rate - promised.heard).abs() < 4.5 * spread, "{rounds} rounds, {p}: {rate} for {}", promised.heard);
            assert!((mean - promised.mean_rounds).abs() < 0.5);
            println!("{rounds} rounds, right in {:.0} %: \"heard\" in {:.2} % of {SESSIONS} sessions, promised {:.2} %; {mean:.1} rounds, promised {:.1}", 100.0 * p, 100.0 * rate, 100.0 * promised.heard, promised.mean_rounds);
        }
    }
}

#[test]
fn a_preference_is_found_on_either_side() {
    let mut dice = Dice(2);
    for (p, verdict) in [(0.85, Verdict::PrefersA), (0.15, Verdict::PrefersB), (0.5, Verdict::NoPreference)] {
        let n = (0..4000).filter(|_| {
            let mut s = Session::new(plan(Task::Preference, 40, 0), &mut dice).unwrap();
            listen(&mut s, p, &mut dice);
            s.outcome().unwrap().verdict == verdict
        });
        assert!(n.count() > 3700, "{verdict:?}");
    }
}

/// Every end a test of this length can come to.
fn ends(l: &Limits) -> std::collections::BTreeMap<(usize, i32), Stop> {
    let (mut ends, mut now) = (std::collections::BTreeMap::new(), std::collections::BTreeSet::from([0]));
    for n in 1..=l.rounds {
        let mut next = std::collections::BTreeSet::new();
        for lead in now.iter().flat_map(|d| [d - 1, d + 1]) {
            match l.stop(n, lead) {
                Some(s) => drop(ends.insert((n, lead), s)),
                None => drop(next.insert(lead)),
            }
        }
        now = next;
    }
    ends
}

/// What is said to be possible after a test holds the truth in 95 of 100 tests on each side, whatever the truth and wherever it stopped.
fn the_share_holds_the_truth(rounds: usize, preference: bool) {
    let l = Limits::of(rounds, preference).unwrap();
    let ends: std::collections::BTreeMap<_, _> = ends(l).into_iter().map(|((n, lead), s)| ((n, lead), l.interval(n, lead, s))).collect();
    for i in 1..20 {
        let p = i as f64 / 20.0;
        // The chance of each end, walked once more by itself.
        let (mut q, mut below, mut above) = (std::collections::BTreeMap::from([(0i32, 1.0)]), 0.0, 0.0);
        for n in 1..=rounds {
            let mut next = std::collections::BTreeMap::new();
            for (lead, x) in q {
                for (to, x) in [(lead + 1, x * p), (lead - 1, x * (1.0 - p))] {
                    match ends.get(&(n, to)) {
                        Some(s) => {
                            below += if p < s.low { x } else { 0.0 };
                            above += if p > s.high { x } else { 0.0 };
                        }
                        None => *next.entry(to).or_insert(0.0) += x,
                    }
                }
            }
            q = next;
        }
        assert!(below <= 0.0501 && above <= 0.0501, "{rounds} {preference} {p}: {below} {above}");
    }
}

#[test]
fn the_share_holds_the_truth_in_abx() {
    Limits::lengths().for_each(|n| the_share_holds_the_truth(n, false));
}
#[test]
fn the_share_holds_the_truth_in_a_preference() {
    Limits::lengths().for_each(|n| the_share_holds_the_truth(n, true));
}

#[test]
fn a_step_of_the_check_is_passed_by_luck_in_four_of_a_hundred() {
    assert!((control_pass_rate(0.5) - 0.041).abs() < 0.0002);
    let mut dice = Dice(3);
    for (p, steps) in [(0.5, 1), (0.95, 1)] {
        let n = (0..20_000).filter(|_| {
            let mut s = Session::new(plan(Task::Abx, 16, steps), &mut dice).unwrap();
            while let Phase::Control(_) = s.phase() {
                let x = hear(&mut s, Button::X);
                let right = if x == Side::A { Button::A } else { Button::B };
                let wrong = if x == Side::A { Button::B } else { Button::A };
                s.answer(if dice.unit() < p { right } else { wrong }, 0.0).unwrap();
            }
            s.checks()[0].passed
        });
        assert!((n.count() as f64 / 20_000.0 - control_pass_rate(p)).abs() < 0.008);
    }
}

#[test]
fn luck_and_heard_go_together() {
    for rounds in Limits::lengths() {
        let l = Limits::of(rounds, false).unwrap();
        for ((n, lead), s) in ends(l) {
            let (luck, share) = (l.luck(n, lead, s), l.interval(n, lead, s));
            assert_eq!(s == Stop::Heard, luck <= 0.05, "{rounds}: {n} {lead} {luck}");
            assert_eq!(s == Stop::Heard, share.low >= 0.5 - 1e-6, "{rounds}: {n} {lead} {share:?}");
            assert!(share.low <= share.high);
        }
    }
}
