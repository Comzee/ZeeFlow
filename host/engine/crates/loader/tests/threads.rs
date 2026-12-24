// SPDX-License-Identifier: MIT
//! The loader's thread budget: exactly one thread of its own, ended when it is dropped. Its own test binary, so no other test's
//! loader is in this process to be counted.
mod common;
use common::*;
use engine_loader::{Entry, Loader, live_workers};
use std::time::Duration;

fn loader_threads() -> usize {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .filter(|t| std::fs::read_to_string(t.as_ref().unwrap().path().join("comm")).map(|c| c.trim() == "loader").unwrap_or(false))
        .count()
}

#[test]
fn one_worker_thread_does_everything() {
    let server = Server::start();
    for i in 1..=3 {
        server.ok(&format!("/t/{i}.flac"), &flac::encode(&Spec::new(44_100, 16, 2, 20_000 + i)).bytes);
    }
    assert_eq!(loader_threads(), 0);
    assert_eq!(live_workers(), 0);
    let l = Loader::start(config(&[&server.origin()]));
    let list: Vec<Entry> = (1..=3).map(|i| Entry { id: format!("r{i}"), uri: server.url(&format!("/t/{i}.flac")) }).collect();
    l.set_list(&list, Some("r1")).unwrap();
    // current and preload both done, by the one thread
    assert!(l.wait_current(Duration::from_secs(10)).ready().is_some());
    assert!(l.wait_next(Duration::from_secs(10)).ready().is_some());
    assert_eq!(loader_threads(), 1);
    assert_eq!(live_workers(), 1);
    drop(l);
    // The drop joins the worker, so the worker's last instruction (its guard counting it out) has run: exact, not eventual.
    // (procfs may list a task for a moment after its thread was joined: it is not what this asserts.)
    assert_eq!(live_workers(), 0);
}
