// SPDX-License-Identifier: MIT
//! The card behind the ordinary convolution engine: who computes what, and when the card is open.
mod common;
#[path = "common/soft_card.rs"]
mod soft_card;
use common::*;
use dsp_api::Resampler;
use dsp_card::{shared::*, Offload, Outcome, Placement};
use soft_card::*;
use std::{sync::{atomic::{AtomicU64, Ordering::*}, Arc, Mutex}, thread, time::{Duration, Instant}};

fn run(c: &mut Box<dyn Resampler>, x: &[f64]) -> Vec<f64> {
    let mut y = Vec::new();
    for p in x.chunks(500) { c.process(p, &mut y); }
    c.flush(&mut y);
    y
}
/// The ordinary engine ends at the last sample's own place, the card's stand-in at the last one a tap reaches.
fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() >= b.len());
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12));
}

#[test]
fn long_filters_go_to_the_card_and_it_closes_after_them() {
    let (knobs, opened, told): (Arc<Knobs>, Arc<AtomicU64>, Arc<Mutex<Vec<(usize, Outcome)>>>) = Default::default();
    let (k, o, t) = (knobs.clone(), opened.clone(), told.clone());
    let card = SharedCard::with(
        Box::new(move || { o.fetch_add(1, Relaxed); Offload::with_boards(Some(soft_card(&k)), None, u64::MAX) }),
        5000, Duration::from_millis(50), Arc::new(move |f, w| t.lock().unwrap().push((f.taps.len(), w.clone()))));
    let engine = card.convolver();
    let (short, long, room) = (random_fir(4000, 4, 1), random_fir(6000, 4, 1), random_fir(6000, 1, 1));
    let x = noise(9000, 4);

    let mut a = engine(&short, 2).unwrap();
    assert!(!card.is_open(), "a short filter opens no card");
    close(&run(&mut a[0], &x), &run(&mut dsp_convolver::resamplers(&short, 1).unwrap()[0], &x));

    let mut b = engine(&long, 2).unwrap();
    assert!(card.is_open());
    let want = run(&mut dsp_convolver::resamplers(&long, 1).unwrap()[0], &x);
    for c in &mut b { close(&run(c, &x), &want); }
    assert!(knobs.started.load(Relaxed) > 0);
    // Convolution has no card here: the processor does it, and the reason is told.
    assert_eq!(card.processes(&room, 2).unwrap().len(), 2);
    assert_eq!(*told.lock().unwrap(), [(6000, Outcome::Card), (6000, Outcome::Processor)]);

    // The next track comes at once and finds the card open; only when nothing is left does it close.
    drop(b);
    let b = engine(&long, 2).unwrap();
    thread::sleep(Duration::from_millis(120));
    assert!(card.is_open() && opened.load(Relaxed) == 1);
    drop(b);
    let end = Instant::now() + Duration::from_secs(5);
    while card.is_open() && Instant::now() < end { thread::sleep(Duration::from_millis(5)); }
    assert!(!card.is_open());
    drop(engine(&long, 1).unwrap());
    assert_eq!(opened.load(Relaxed), 2);
}

/// Without a card, or without the feature, the ordinary engine does the work and nothing else changes.
#[test]
fn no_card_no_difference() {
    let told: Arc<Mutex<Vec<Outcome>>> = Arc::default();
    let t = told.clone();
    let nowhere = Placement { filters: dsp_card::Place::Card(dsp_card::Which::Number(77)), ..Placement::OFF };
    let card = SharedCard::new(nowhere, 1000, Arc::new(move |_, w| t.lock().unwrap().push(w.clone())));
    let fir = random_fir(6000, 2, 1);
    let x = noise(5000, 4);
    let y = run(&mut card.convolver()(&fir, 1).unwrap()[0], &x);
    assert!(y == run(&mut dsp_convolver::resamplers(&fir, 1).unwrap()[0], &x));
    assert!(matches!(&told.lock().unwrap()[..], [Outcome::FellBack(_)]));
}

#[test]
fn every_choice_has_a_placement() {
    for (name, text) in CHOICES { assert!(placement(name).is_some() && !text.is_empty()); }
    assert!(placement("sometimes").is_none());
}
