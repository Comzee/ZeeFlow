// SPDX-License-Identifier: MIT
//! A few helper threads that share out independent pieces of one block.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::Arc;
use std::thread::JoinHandle;

type Task = *const (dyn Fn(usize) + Sync);

struct Shared {
    task: UnsafeCell<Option<Task>>,
    jobs: AtomicUsize,
    next: AtomicUsize,
    working: AtomicUsize,
    round: AtomicUsize,
    quit: AtomicBool,
    failed: AtomicBool,
}

// SAFETY: `task` is written only while no helper is working (see `run`), and read only after `round` has changed.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

impl Shared {
    fn work(&self, task: Task) {
        loop {
            let job = self.next.fetch_add(1, Relaxed);
            if job >= self.jobs.load(Relaxed) {
                return;
            }
            // SAFETY: `run` keeps the closure alive until every helper has finished.
            unsafe { (*task)(job) };
        }
    }
}

/// Helper threads, and the calling thread. With one thread there are no helpers and nothing is shared.
///
/// Between blocks the helpers sleep, so each block costs one wake-up call to the system per helper. With one
/// thread the engine makes no system calls at all.
pub struct Pool {
    shared: Arc<Shared>,
    helpers: Vec<JoinHandle<()>>,
}

/// How often a thread looks for work before it goes to sleep: some tens of microseconds, enough to bridge the
/// steps of one cycle.
// SOURCE: own | docs/dsp/convolver-notes.md "Tuning values"
const LOOKS: usize = 2_000;

impl Pool {
    pub fn new(threads: usize) -> Self {
        let shared = Arc::new(Shared {
            task: UnsafeCell::new(None),
            jobs: AtomicUsize::new(0),
            next: AtomicUsize::new(0),
            working: AtomicUsize::new(0),
            round: AtomicUsize::new(0),
            quit: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        });
        let helpers = (1..threads.max(1))
            .map(|_| {
                let shared = shared.clone();
                std::thread::spawn(move || help(&shared))
            })
            .collect();
        Pool { shared, helpers }
    }

    pub fn threads(&self) -> usize {
        self.helpers.len() + 1
    }

    /// Calls `f(0)`, `f(1)`, ... `f(jobs - 1)`, in any order and on any thread, and returns when all are done.
    // SOURCE: public | E. Battenberg, R. Avizienis, "Implementing real-time partitioned convolution algorithms on conventional operating systems", DAFx-11, 2011, section 3.3 (one signal to start, an atomic counter to finish)
    fn run(&mut self, jobs: usize, f: &(dyn Fn(usize) + Sync)) {
        if self.helpers.is_empty() || jobs < 2 {
            return (0..jobs).for_each(f);
        }
        let s = &*self.shared;
        // SAFETY: only the lifetime is dropped; this function does not return before every helper is done with it.
        let task: Task = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), Task>(f) };
        // SAFETY: `working` is zero here, so no helper touches the cell.
        unsafe { *s.task.get() = Some(task) };
        s.jobs.store(jobs, Relaxed);
        s.next.store(0, Relaxed);
        s.working.store(self.helpers.len(), Relaxed);
        s.round.fetch_add(1, Release);
        for h in &self.helpers {
            h.thread().unpark();
        }
        s.work(task);
        let mut looks = 0;
        while s.working.load(Acquire) != 0 {
            looks += 1;
            if looks < LOOKS {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
        assert!(!s.failed.load(Relaxed), "a helper thread failed");
    }

    /// Cuts `data` into pieces of `size` and calls `f(i, piece i)` for each, shared out over the threads.
    pub fn each<T: Send>(&mut self, data: &mut [T], size: usize, f: impl Fn(usize, &mut [T]) + Sync) {
        struct Base<T>(*mut T);
        unsafe impl<T: Send> Sync for Base<T> {}
        assert_eq!(data.len() % size, 0);
        let (jobs, base) = (data.len() / size, Base(data.as_mut_ptr()));
        let base = &base;
        self.run(jobs, &|i| {
            // SAFETY: `run` hands out each `i < jobs` once, so the pieces are inside `data` and never overlap.
            f(i, unsafe { std::slice::from_raw_parts_mut(base.0.add(i * size), size) })
        });
    }
}

fn help(s: &Shared) {
    struct Done<'a>(&'a Shared);
    impl Drop for Done<'_> {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.failed.store(true, Relaxed);
            }
            self.0.working.fetch_sub(1, Release);
        }
    }
    let mut seen = 0;
    loop {
        let mut looks = 0;
        while s.round.load(Acquire) == seen {
            looks += 1;
            if looks < LOOKS {
                std::hint::spin_loop();
            } else {
                std::thread::park();
            }
        }
        seen += 1;
        if s.quit.load(Relaxed) {
            return;
        }
        let _done = Done(s);
        // SAFETY: the change of `round` came after the task was written.
        s.work(unsafe { (*s.task.get()).unwrap() });
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.quit.store(true, Relaxed);
        self.shared.round.fetch_add(1, Release);
        for h in self.helpers.drain(..) {
            h.thread().unpark();
            let _ = h.join();
        }
    }
}
