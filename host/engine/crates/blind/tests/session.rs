// SPDX-License-Identifier: MIT
//! What a listener can and cannot learn before the end.

use engine_blind::*;

fn session(task: Task, rounds: usize, steps: usize) -> Session {
    Session::new(Plan { task, rounds, steps }, &mut SystemCoins::open().unwrap()).unwrap()
}

/// Pressed and played.
fn hear(s: &mut Session, button: Button) -> Side {
    let side = s.select(button).unwrap();
    s.heard();
    side
}

#[test]
fn the_order_is_locked_before_the_first_round_and_can_be_checked_after_the_last() {
    let mut s = session(Task::Abx, 16, 2);
    let seal = s.seal().to_string();
    assert!(s.opened().is_none());
    let mut heard = Vec::new();
    s.leave_control();
    while s.phase() == Phase::Rounds {
        heard.push(hear(&mut s, Button::X));
        assert_ne!(hear(&mut s, Button::Y), *heard.last().unwrap());
        assert_eq!((s.select(Button::A), s.select(Button::B)), (Ok(Side::A), Ok(Side::B)));
        assert_eq!(s.answer(Button::A, 1.0).unwrap(), None, "the score stays hidden");
        assert_eq!(s.seal(), seal);
        assert_eq!(s.outcome().is_some(), s.phase() == Phase::Over);
    }
    let (rounds, text) = s.opened().unwrap();
    assert_eq!(sha256_hex(text.as_bytes()), seal);
    let order: String = heard.iter().map(|x| if *x == Side::A { 'A' } else { 'B' }).collect();
    assert!(text.split("rounds ").last().unwrap().starts_with(&order), "{text} {order}");
    assert!(rounds.iter().zip(&heard).all(|(r, h)| r.hidden == *h));
}

#[test]
fn an_answer_needs_ears() {
    let mut s = session(Task::Abx, 16, 1);
    assert_eq!(s.answer(Button::A, 0.0), Err(Refused::NotListened));
    hear(&mut s, Button::B);
    assert_eq!(s.answer(Button::A, 0.0), Err(Refused::NotListened));
    // Pressed, but not played.
    s.select(Button::X).unwrap();
    assert_eq!(s.answer(Button::A, 0.0), Err(Refused::NotListened));
    s.heard();
    assert_eq!(s.answer(Button::X, 0.0), Err(Refused::NoSuchButton));
    assert!(s.answer(Button::A, 0.0).unwrap().is_some(), "the check says what was right");
    // The next round begins at A, with ears that have heard nothing of it.
    assert_eq!((s.selected(), s.sounds(), s.may_answer()), (Button::A, Side::A, false));

    let mut s = session(Task::Preference, 16, 0);
    assert_eq!(s.select(Button::X), Err(Refused::NoSuchButton));
    hear(&mut s, Button::Two);
    assert_eq!(s.answer(Button::Two, 0.0), Err(Refused::NotListened), "One was to play first, and was not heard");
    hear(&mut s, Button::One);
    s.answer(Button::Two, 0.0).unwrap();
    assert_eq!(s.selected(), Button::One);
}

#[test]
fn a_test_that_was_given_up_shows_nothing() {
    let mut s = session(Task::Abx, 40, 1);
    s.leave_control();
    for _ in 0..5 {
        // Right every time.
        let x = hear(&mut s, Button::X);
        s.answer(if x == Side::A { Button::A } else { Button::B }, 0.0).unwrap();
    }
    s.end();
    let o = s.outcome().unwrap();
    assert_eq!((o.verdict, o.right, o.rounds, o.luck, o.share), (Verdict::Unfinished, 5, 5, None, None));
    assert!(o.says_nothing());
    assert_eq!((s.select(Button::A), s.answer(Button::A, 0.0)), (Err(Refused::Over), Err(Refused::Over)));
    s.end();
    assert_eq!(s.outcome().unwrap().rounds, 5);
}

#[test]
fn not_heard_without_the_check_says_nothing() {
    for passes in [false, true] {
        let mut s = session(Task::Abx, 16, 2);
        while s.phase() != Phase::Over {
            let step = s.phase() == Phase::Control(0);
            let x = hear(&mut s, Button::X);
            // Right in the first step only, if at all.
            let right = step && passes;
            s.answer(if (x == Side::A) == right { Button::A } else { Button::B }, 0.0).unwrap();
        }
        let o = s.outcome().unwrap();
        assert_eq!((o.verdict, o.control, o.says_nothing()), (Verdict::NotHeard, passes.then_some(0), !passes));
        assert!(o.swapped, "never right is no accident");
        assert!(o.heard_share().unwrap().high == 0.0);
    }
}

#[test]
fn only_lengths_with_known_rates() {
    for rounds in [0, 1, 10, 41, 1000] {
        assert!(Session::new(Plan { task: Task::Abx, rounds, steps: 0 }, &mut SystemCoins::open().unwrap()).is_err());
    }
}

/// The system's coins: 200,000 are fair, and one says nothing about the next.
#[test]
fn the_coins_are_fair() {
    let mut coins = SystemCoins::open().unwrap();
    let x: Vec<bool> = (0..200_000).map(|_| coins.flip().unwrap()).collect();
    let share = |n: usize, of: usize| (n as f64 / of as f64 - 0.5).abs() * 2.0 * (of as f64).sqrt();
    assert!(share(x.iter().filter(|b| **b).count(), x.len()) < 5.0);
    for lag in 1..=16 {
        assert!(share(x.windows(lag + 1).filter(|w| w[0] == w[lag]).count(), x.len() - lag) < 5.5, "lag {lag}");
    }
}
