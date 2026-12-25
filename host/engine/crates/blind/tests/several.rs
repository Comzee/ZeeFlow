// SPDX-License-Identifier: MIT
//! Several tests, and the best of them told. Somebody who hears nothing makes ten: how often does one say "heard", and how often does that finding
//! stand when all ten are counted together (Holm's rule, as in `player/app/src/zeeflow_player/listening.py`)?

use engine_blind::{Button, Coins, Phase, Plan, Session, Side, Task, Verdict};

struct Dice(u64);
impl Coins for Dice {
    fn flip(&mut self) -> std::io::Result<bool> {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        Ok(self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 63 == 1)
    }
}

/// Pressed and played.
fn hear(s: &mut Session, button: Button) -> Side {
    let side = s.select(button).unwrap();
    s.heard();
    side
}

/// One test by somebody who is right in so many of 1024 rounds: its luck when it says "heard".
fn taken(right: u32, rounds: usize, dice: &mut Dice) -> Option<f64> {
    let mut s = Session::new(Plan { task: Task::Abx, rounds, steps: 0 }, dice).unwrap();
    while s.phase() != Phase::Over {
        let is_b = hear(&mut s, Button::X) == Side::B;
        let good = (0..10).fold(0, |n, _| 2 * n + dice.flip().unwrap() as u32) < right;
        let said = if is_b == good { Button::B } else { Button::A };
        s.answer(said, 0.0).unwrap();
    }
    let o = s.outcome().unwrap();
    o.luck.filter(|_| o.verdict == Verdict::Heard)
}

#[test]
fn the_best_of_ten_tests_is_luck_in_two_of_five_cases_and_counted_together_in_one_of_twenty() {
    let (mut dice, sets, tests) = (Dice(77), 4000, 10);
    let (mut alone, mut stands) = (0, 0);
    for _ in 0..sets {
        let best = (0..tests).filter_map(|_| taken(512, 25, &mut dice)).fold(f64::INFINITY, f64::min);
        alone += best.is_finite() as usize;
        // Holm: one finding stands exactly if the best does.
        stands += (best <= 0.05 / tests as f64) as usize;
    }
    let share = |n: usize| n as f64 / sets as f64;
    println!("ten tests of somebody who hears nothing: one says heard in {:.1} %, and it stands in {:.1} %", 100.0 * share(alone), 100.0 * share(stands));
    assert!((0.36..0.43).contains(&share(alone)), "{}", share(alone));
    assert!(share(stands) < 0.06, "{}", share(stands));
}

/// A test ends as soon as it is clear, so a single one never has little enough luck to stand among ten. The same test once more does it.
#[test]
fn a_true_finding_among_ten_stands_after_the_same_test_once_more() {
    let (mut dice, sets, all) = (Dice(5), 4000, 11.0);
    // Fisher's rule for two.
    let both = |p: f64, q: f64| p * q * (1.0 - (p * q).ln());
    let mut found = Vec::new();
    for (name, right) in [("hears nothing", 512), ("right in 70 %", 717), ("right in 80 %", 819), ("right in 90 %", 922)] {
        let (mut first, mut alone, mut again) = (0, 0, 0);
        for _ in 0..sets {
            let Some(p) = taken(right, 25, &mut dice) else { continue };
            first += 1;
            alone += (p <= 0.05 / (all - 1.0)) as usize;
            again += taken(right, 25, &mut dice).is_some_and(|q| both(p, q) <= 0.05 / all) as usize;
        }
        let share = |n: usize| n as f64 / sets as f64;
        println!("{name}: heard in the first test {:.1} %, that stands among ten {:.1} %, after the same test again {:.1} %", 100.0 * share(first), 100.0 * share(alone), 100.0 * share(again));
        found.push((share(alone), share(again)));
    }
    assert!(found[0].1 < 0.005, "ten times this is the chance that luck stands: {found:?}");
    assert!(found[3].0 < 0.01 && (0.75..0.83).contains(&found[3].1), "{found:?}");
}
