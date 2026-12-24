// SPDX-License-Identifier: MIT
//! Measures what the DSP parts cost on this computer (`engine_core::speed`): as a table with `--bench`, and by itself while
//! nothing plays.
//!
//! The results are kept in a small file. Its first line names the processor and this very program: with another of either, they are
//! measured again.

use crate::place;
use dsp_api::Registry;
use engine_control::engine::{Engine, State};
use engine_core::CoreEngine;
use engine_core::speed::{Job, Speeds, Stage, jobs, measure};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// So long nothing must have played before it begins.
const QUIET: Duration = Duration::from_secs(10);
/// Less memory than this to spare, and nothing is measured: the longest filter takes half of it.
const LEAST_MEMORY_KIB: u64 = 1 << 20;
/// The pause after each measurement: four fifths of the time the processor stays free.
const REST: u32 = 4;

/// Prints nanoseconds per sample, and what two channels take of one processor.
pub fn table(registry: &Registry) {
    println!("Two channels, percent of one processor, at multiples of 44.1 kHz (at 48 kHz it is 9 % more).");
    println!("Each channel has a thread of its own: up to 200 % can work, if two processors are free.");
    let mut last: Option<(Stage, String)> = None;
    for job in jobs(registry) {
        if last.as_ref().map(|l| l.0) != Some(job.stage) {
            let rates: String = job.stage.rates().iter().map(|r| format!("{:>9}", if *r < 64 { format!("{:.1}k", *r as f32 * 44.1) } else { format!("DSD{r}") })).collect();
            print!("\n\n{:32}{rates}", job.stage.name());
        }
        if last.as_ref().is_none_or(|l| (l.0, &l.1) != (job.stage, &job.name)) {
            print!("\n{:32}", job.name);
            last = Some((job.stage, job.name.clone()));
        }
        match measure(registry, &job, place::thread_time) {
            Some(ns) => print!("{:>8.1}%", ns * 1e-9 * job.rate as f32 * 44_100.0 * 2.0 * 100.0),
            None => print!("{:>9}", "-"),
        }
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
    println!();
}

/// What Linux says other programs could still have.
fn memory_to_spare() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    info.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?.split_whitespace().next()?.parse().ok()
}

/// This processor and this program.
fn mark() -> String {
    let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = info.lines().find(|l| l.starts_with("model name") || l.starts_with("CPU part")).and_then(|l| l.split(':').nth(1)).unwrap_or("unknown").trim();
    // FNV-1a over the program's own file.
    let program = std::fs::read("/proc/self/exe").unwrap_or_default();
    let sum = program.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    format!("# {model}, program {sum:016x}")
}

fn read(path: &PathBuf, mark: &str) -> Speeds {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    match text.split_once('\n') {
        Some((first, rest)) if first == mark => Speeds::from_text(rest),
        _ => Speeds::default(),
    }
}

/// Whole or not at all. Where it may not write, as in the VM, it is measured again after each start.
fn write(path: &PathBuf, mark: &str, speeds: &Speeds) {
    let new = path.with_extension("speeds.new");
    if std::fs::write(&new, format!("{mark}\n{}", speeds.to_text())).is_ok() {
        let _ = std::fs::rename(&new, path);
    }
}

/// Gives the engine what is known, and measures the rest on a thread of its own whenever nothing has played for a while.
/// `cpu`: a processor the DSP is pinned to. Without one the figures are only shown: a slower processor may have made them.
pub fn in_the_background(engine: Arc<Mutex<CoreEngine>>, registry: Registry, path: PathBuf, step: Option<dsp_dsd_rate::Method>, cpu: Option<usize>) {
    let work = move || {
        let pinned = cpu.is_some_and(|cpu| place::pin(0, cpu).is_ok());
        place::be_nice();
        // Another way up to DSD costs something else.
        let mark = step.map_or_else(mark, |way| format!("{}, {way:?}", mark()));
        let engine = || engine.lock().unwrap_or_else(|p| p.into_inner());
        let idle = || {
            let s = engine().status();
            (s.state == State::Stopped && memory_to_spare().is_none_or(|kib| kib >= LEAST_MEMORY_KIB)).then_some(s.play_serial)
        };
        let known = read(&path, &mark);
        engine().set_speeds(known.clone(), pinned);
        let missing = jobs(&registry).into_iter().filter(|j| !known.has(j)).collect();
        while_idle(missing, known, QUIET, idle, |job| measure(&registry, job, place::thread_time), |speeds| {
            engine().set_speeds(speeds.clone(), pinned);
            write(&path, &mark, speeds);
        });
    };
    // Without it the figures are the author's: nothing to stop for.
    let _ = std::thread::Builder::new().name("measure".into()).spawn(work);
}

/// `idle` gives the number of plays so far, `None` during one. A measurement that a play came into does not count. `keep` gets the
/// results before each wait and at the end.
fn while_idle(missing: Vec<Job>, mut speeds: Speeds, quiet: Duration, idle: impl Fn() -> Option<u64>, measure: impl Fn(&Job) -> Option<f32>, keep: impl Fn(&Speeds)) {
    let mut missing = missing.into_iter().peekable();
    while missing.peek().is_some() {
        let plays = idle();
        std::thread::sleep(quiet);
        if plays.is_none() || idle() != plays {
            continue;
        }
        while let Some(job) = missing.peek() {
            let began = std::time::Instant::now();
            let ns = measure(job);
            if idle() != plays {
                break;
            }
            speeds.insert(job.clone(), ns);
            missing.next();
            std::thread::sleep(began.elapsed() * REST);
        }
        keep(&speeds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_measured_during_a_play() {
        use std::cell::{Cell, RefCell};
        // The second measurement has a play begin in it, which lasts for five looks.
        let (looks, plays, measured, kept) = (Cell::new(0), Cell::new(0), RefCell::new(Vec::new()), Cell::new(0));
        let idle = || {
            looks.set(looks.get() - 1);
            (looks.get() < 0).then_some(plays.get())
        };
        let measure = |job: &Job| {
            assert!(looks.get() <= 0, "a play is on");
            measured.borrow_mut().push(job.rate);
            if measured.borrow().len() == 2 {
                (looks.set(6), plays.set(1));
            }
            Some(measured.borrow().len() as f32)
        };
        let job = |rate| Job { stage: Stage::Shaper, name: "tpdf".into(), rate };
        while_idle(vec![job(1), job(2), job(4)], Speeds::default(), Duration::from_millis(1), idle, measure, |s| {
            kept.set(kept.get() + 1);
            // The result with the play in it is not there, the one after it is.
            assert_eq!(s.ns(Stage::Shaper, "tpdf", 2), [None, Some(3.0)][kept.get() - 1]);
        });
        assert_eq!((&measured.borrow()[..], kept.get()), (&[1, 2, 2, 4][..], 2));
    }

    #[test]
    fn the_memory_to_spare_is_known() {
        assert!(memory_to_spare().unwrap() > 1000);
    }

    #[test]
    fn the_file_counts_only_for_this_program_on_this_processor() {
        let path = std::env::temp_dir().join(format!("zeeflow-speeds-{}", std::process::id()));
        let mut s = Speeds::default();
        s.insert(Job { stage: Stage::Shaper, name: "tpdf".into(), rate: 16 }, Some(3.0));
        write(&path, &mark(), &s);
        assert_eq!(read(&path, &mark()), s);
        assert_eq!(read(&path, "# another"), Speeds::default());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read(&path, &mark()), Speeds::default());
    }
}
