// SPDX-License-Identifier: MIT
//! Renders every change a listener can make, for `dsp-change/design/heard.py`, which says how loud each one is. For all `*.raw` in the folder
//! `ZF_HEARD` (stereo, 32-bit words that hold 24 bits, 44.1 kHz) it writes the words that leave the engine (`.out`), the frame of each command (`.txt`) and the setup.
//! `ZF_HEARD_SETUP`: words from `pcm176 pcm352 pcm705 dsd64 dsd256 limiter soft-edges quick-pause`, and the name of the way changes are made.
//! With `seeks` it is 16 seeks to places all over a tone's period, and nothing else: how much one is heard depends on the place.
//! Without `ZF_HEARD` there is nothing to do.

mod support;

use engine_control::engine::*;
use engine_core::{Changes, DsdOutput};
use std::fmt::Write as _;
use support::*;

/// The target asks as a real one does, in real time.
fn while_it_asks(b: &mut Bench, what: impl FnOnce(&mut engine_core::CoreEngine)) {
    let (sender, over) = (b.engine.sender().clone(), std::sync::atomic::AtomicBool::new(false));
    std::thread::scope(|s| {
        s.spawn(|| {
            while !over.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = sender.fake().advance(5_000_000);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        });
        what(&mut b.engine);
        over.store(true, std::sync::atomic::Ordering::Relaxed);
    });
}

#[test]
fn render() {
    let Ok(dir) = std::env::var("ZF_HEARD") else { return };
    let setup = std::env::var("ZF_HEARD_SETUP").unwrap_or_default();
    let has = |w: &str| setup.split_whitespace().any(|s| s == w);
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "raw")).collect();
    files.sort();
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let x: Vec<i32> = words(&bytes);
        let mut list = outputs();
        let o = &mut list[0];
        (o.filter, o.filter_hires, o.dither, o.bits) = ("kaiser".into(), "kaiser".into(), "tpdf".into(), 24);
        o.max_rate_hz = if has("pcm705") || has("dsd64") || has("dsd256") { 768_000 } else if has("pcm352") { 352_800 } else { 176_400 };
        o.quick_pause = has("quick-pause");
        if has("limiter") {
            o.processes = vec!["limiter-patient".into()];
        }
        if let Some(d) = ["dsd64", "dsd256"].into_iter().find(|d| has(d)) {
            o.dsd = Some(DsdOutput { wire: engine_sender::Format::DsdU32, highest: 256, both_families: true, modulator: "seven-pair".into(), direct: false });
            o.format = Some(d.into());
        }
        let mut b = Bench::new(list);
        if let Some(changes) = setup.split_whitespace().find_map(Changes::of) {
            b.engine.set_changes(PLAIN, changes);
        }
        b.engine.set_soft_edges(PLAIN, has("soft-edges"));
        let level = |db: f64| outputs()[0].limits.level(db).unwrap();
        activate(&mut b.engine, PLAIN, level(0.0)).unwrap();
        for name in ["a", "b"] {
            b.server.ok(&path(name), &flac::encode_samples(&flac::Spec::new(44_100, 24, 2, x.len() / 2), x.clone(), flac::Lies::default()).bytes);
        }
        b.play(&["a", "b"]);
        let save = |b: &Bench, mut log: String| {
            writeln!(log, "rate {}", b.engine.sender().fake().calls().iter().rfind(|c| c.name == "start").unwrap().rate_hz).unwrap();
            writeln!(log, "streams {}", b.opened_streams()).unwrap();
            let out: Vec<u8> = b.sent(1).iter().flat_map(|w| w.to_le_bytes()).collect();
            std::fs::write(file.with_extension("out"), out).unwrap();
            std::fs::write(file.with_extension("txt"), log).unwrap();
            std::fs::write(file.with_extension("setup"), &setup).unwrap();
            println!("{} done", file.display());
        };
        let mut log = String::new();
        let mut at = |b: &Bench, what: &str| {
            let frames = if b.opened() == 0 { 0 } else { b.engine.sender().fake().block_count(1).unwrap().1 / 8 };
            writeln!(log, "{what} {frames}").unwrap();
        };
        b.advance(0.8);
        at(&b, "nothing");
        b.advance(1.0);
        if has("seeks") {
            for k in 0..16 {
                at(&b, &format!("seek{k}"));
                b.engine.seek(id("a"), 1.2 + 0.0008234 * (k * k % 97) as f64).unwrap();
                b.settle();
                b.advance(1.0);
            }
            at(&b, "over");
            save(&b, log);
            continue;
        }
        for (what, db) in [("down20", -20.0), ("up20", 0.0), ("mute", -60.0), ("unmute", 0.0)] {
            at(&b, what);
            b.engine.set_volume(level(db)).unwrap();
            b.settle();
            b.advance(1.0);
        }
        // Down by 45 dB and up again in 3 s.
        at(&b, "drag");
        for n in (1..=15).chain((0..15).rev()) {
            b.engine.set_volume(level(-3.0 * n as f64)).unwrap();
            b.settle();
            b.advance(0.1);
        }
        b.advance(1.0);
        // By 20 dB and back, as fast as the target asks.
        at(&b, "shake");
        for n in 0..10 {
            b.engine.set_volume(level([-20.0, 0.0][n % 2])).unwrap();
            b.settle();
            b.advance(0.1);
        }
        b.advance(1.0);
        // Everything at once.
        at(&b, "burst");
        for step in 0..5 {
            match step {
                0 | 2 => b.engine.pause().unwrap(),
                1 => b.engine.resume().unwrap(),
                3 => {
                    b.engine.resume().unwrap();
                    b.engine.seek(id("a"), 3.21).unwrap();
                    b.engine.set_volume(level(-20.0)).unwrap();
                }
                _ => b.engine.set_volume(level(0.0)).unwrap(),
            }
            b.settle();
            b.advance(0.1);
        }
        b.advance(1.0);
        at(&b, "pause");
        b.engine.pause().unwrap();
        b.settle();
        b.advance(1.0);
        at(&b, "resume");
        b.engine.resume().unwrap();
        b.settle();
        b.advance(1.0);
        at(&b, "seek");
        b.engine.seek(id("a"), 1.2345).unwrap();
        b.settle();
        b.advance(1.0);
        at(&b, "filter");
        b.engine.set_dsp(PLAIN, &[(DspKind::Filter1x, id("kaiser-long"))], Apply::Now).unwrap();
        b.until(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            !b.engine.dsp(PLAIN).pending
        });
        b.advance(1.0);
        at(&b, "next");
        while_it_asks(&mut b, |e| e.start(Start { item_id: id("b"), position_s: 2.0, play: true }).unwrap());
        b.settle();
        b.advance(1.2);
        at(&b, "stop");
        while_it_asks(&mut b, |e| e.stop());
        b.settle();
        // Once more, for the first sample and the last one.
        at(&b, "start");
        b.play(&["a"]);
        b.advance(1.0);
        b.engine.seek(id("a"), x.len() as f64 / 2.0 / 44_100.0 - 1.5).unwrap();
        b.settle();
        at(&b, "end");
        b.play_out();
        at(&b, "over");
        save(&b, log);
    }
}
