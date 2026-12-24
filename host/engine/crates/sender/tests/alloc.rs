// SPDX-License-Identifier: MIT
//! The callback path touches no heap and takes no lock: an allocator or a lock on the stream thread is a wait the stream cannot afford, and the
//! image locks the engine's memory, so what grows per block never comes back.
//!
//! The instrument is the counting allocator of `host/sender/fake/alloc_count.c`, linked into THIS program only: it defines malloc and its family
//! for the whole process, so it sees every heap call of Rust, C and C++, and pthread_mutex_lock. The fake marks each run of a callback, and
//! what happens there is counted apart (`rt_*`). A whole life of an output must leave those at zero, and from its start on nothing in the
//! process may allocate. Planted faults in the source show that the instrument is not blind. The same counts hold the wrapper to its rule for
//! callbacks that misuse it: a control call, a `close` and the drop of an `Output` inside a callback cost no allocation, free or lock there.
//!
//! No libtest harness (Cargo.toml): its own main thread allocates while it waits for a test, and the counters are the whole process's. A
//! static glibc build (`-C target-feature=+crt-static`) cannot link the counting allocator (libc.a defines malloc itself): there, and without
//! the fake, this program says that it checked nothing.

#[cfg(all(zf_fake, not(target_feature = "crt-static")))]
mod common;

#[cfg(all(zf_fake, not(target_feature = "crt-static")))]
mod imp {
    use crate::common::*;
    use engine_sender::{Error, Event, EventKind, Format, IgnoreEvents, Listener, Output, Pull, Sender, Source};
    use std::hint::black_box;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    #[repr(C)]
    #[derive(Default, Clone, Copy, Debug)]
    struct Counts {
        allocs: u64,
        frees: u64,
        rt_allocs: u64,
        rt_frees: u64,
        rt_locks: u64,
    }

    #[link(name = "zf_alloc_count", kind = "static")]
    unsafe extern "C" {
        fn zf_alloc_count_get(out: *mut Counts);
    }

    unsafe extern "C" {
        fn pthread_mutex_lock(m: *mut u64) -> i32;
        fn pthread_mutex_unlock(m: *mut u64) -> i32;
        fn aligned_alloc(align: usize, size: usize) -> *mut u8;
        fn free(p: *mut u8);
    }

    /// The counts since `a`.
    fn since(a: Counts) -> Counts {
        let mut b = Counts::default();
        // SAFETY: a valid out pointer.
        unsafe { zf_alloc_count_get(&mut b) };
        Counts {
            allocs: b.allocs - a.allocs,
            frees: b.frees - a.frees,
            rt_allocs: b.rt_allocs - a.rt_allocs,
            rt_frees: b.rt_frees - a.rt_frees,
            rt_locks: b.rt_locks - a.rt_locks,
        }
    }

    fn now() -> Counts {
        since(Counts::default())
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        None,
        Allocate,
        AllocateOnce,
        AllocateAligned,
        Lock,
    }

    /// Hands out slices of one buffer made before the start.
    struct RingSource {
        buf: Vec<u8>,
        pulls: Arc<AtomicU64>,
        fault: Fault,
        /// a pthread mutex, zeroed: PTHREAD_MUTEX_INITIALIZER
        mutex: [u64; 8],
    }

    impl Source for RingSource {
        fn pull(&mut self, hint: usize) -> Pull<'_> {
            let first = self.pulls.fetch_add(1, Ordering::Relaxed) == 0;
            match self.fault {
                Fault::Allocate => drop(black_box(vec![0u8; 64])),
                Fault::AllocateOnce if first => drop(black_box(vec![0u8; 64])),
                // SAFETY: a fresh allocation, freed once.
                Fault::AllocateAligned => unsafe { free(black_box(aligned_alloc(64, 64))) },
                // SAFETY: this thread's own mutex, larger than a pthread_mutex_t.
                Fault::Lock => unsafe {
                    pthread_mutex_lock(self.mutex.as_mut_ptr());
                    pthread_mutex_unlock(self.mutex.as_mut_ptr());
                },
                _ => {}
            }
            Pull::Block(&self.buf[..hint])
        }
    }

    fn ring(fault: Fault) -> (RingSource, Arc<AtomicU64>) {
        let pulls = Arc::new(AtomicU64::new(0));
        (RingSource { buf: vec![0u8; 1 << 20], pulls: pulls.clone(), fault, mutex: [0; 8] }, pulls)
    }

    /// One whole life of an output. (allocations in the process while it streamed, the counts of its life, its pulls)
    fn life(fault: Fault) -> (u64, Counts, u64) {
        let sender = Sender::new_fake(&engine_sender::fake::FakeOptions::manual()).unwrap();
        let (source, pulls) = ring(fault);
        let events = EventCounter::default();
        let before = now();
        let mut out = sender.open_output(A, &PLAIN, source, events.clone()).unwrap();
        out.set_format(Format::PcmS32, 705_600).unwrap();
        out.start().unwrap();
        sender.fake().advance(0).unwrap();
        until("the listener heard of the connection", || events.0.load(Ordering::Relaxed) == 1);
        let streaming = now();
        for _ in 0..300 {
            sender.fake().advance(100 * MS).unwrap();
            out.status().unwrap();
        }
        let window = since(streaming).allocs;
        out.stop().unwrap();
        assert_eq!(events.0.load(Ordering::Relaxed), 2, "connected and disconnected were delivered");
        out.close().unwrap();
        (window, since(before), pulls.load(Ordering::Relaxed))
    }

    pub fn the_callback_path_allocates_nothing_and_takes_no_lock() {
        let a = now();
        drop(black_box(vec![1u8; 4096]));
        let d = since(a);
        assert_eq!((d.allocs, d.frees, d.rt_allocs, d.rt_frees), (1, 1, 0, 0), "the counting allocator sees this program");

        let (window, d, pulls) = life(Fault::None);
        assert_eq!(pulls, 304);
        assert_eq!((window, d.rt_allocs, d.rt_frees, d.rt_locks), (0, 0, 0, 0), "{d:?}");

        for (fault, allocs, locks) in [(Fault::Allocate, 304, 0), (Fault::AllocateOnce, 1, 0), (Fault::AllocateAligned, 304, 0), (Fault::Lock, 0, 304)] {
            let (_, d, _) = life(fault);
            assert_eq!((d.rt_allocs, d.rt_frees, d.rt_locks), (allocs, allocs, locks), "a planted fault: {d:?}");
        }
    }

    /// The output, for the listener to take once `start` has returned (a std Mutex is a futex of Rust's own and allocates nothing).
    type Slot = Arc<Mutex<Option<Output>>>;

    /// Makes every kind of forbidden call when the stream connects, and answers with what each was told.
    struct Misuser(Sender, Slot, Arc<Mutex<[Option<Error>; 3]>>);

    impl Listener for Misuser {
        fn event(&mut self, e: Event) {
            if e.kind != EventKind::Connected {
                return;
            }
            let mut out = self.1.lock().unwrap().take().expect("start put it there");
            let open = self.0.open_output("bad\0endpoint", &PLAIN, End, IgnoreEvents).err();
            let stop = out.stop().err();
            let failed = out.close().expect_err("a close in a callback");
            *self.2.lock().unwrap() = [open, stop, Some(failed.error)];
            drop(failed); // and with it the output, inside the callback
        }
    }

    struct End;
    impl Source for End {
        fn pull(&mut self, _hint: usize) -> Pull<'_> {
            Pull::End
        }
    }

    pub fn a_callback_that_misuses_the_wrapper_makes_no_allocation_free_or_lock() {
        let sender = fake_sender();
        let (slot, answers) = (Slot::default(), Arc::new(Mutex::new([None; 3])));
        let before = now();
        let mut out = sender.open_output(A, &PLAIN, ring(Fault::None).0, Misuser(sender.clone(), slot.clone(), answers.clone())).unwrap();
        out.set_format(Format::PcmS32, 44_100).unwrap();
        slot.lock().unwrap().insert(out).start().unwrap();
        until("the listener acted", || answers.lock().unwrap()[0].is_some());
        assert_eq!(*answers.lock().unwrap(), [Some(Error::Thread); 3], "before the endpoint is looked at");
        // once the endpoint opens again the dropped output is closed: its threads have ended and all they did is counted
        until("the dropped output was closed", || sender.open_output(A, &PLAIN, End, IgnoreEvents).is_ok());
        let d = since(before);
        assert_eq!((d.rt_allocs, d.rt_frees, d.rt_locks), (0, 0, 0), "{d:?}");
    }
}

#[cfg(all(zf_fake, not(target_feature = "crt-static")))]
fn main() {
    imp::the_callback_path_allocates_nothing_and_takes_no_lock();
    imp::a_callback_that_misuses_the_wrapper_makes_no_allocation_free_or_lock();
    println!("alloc: ok");
}

#[cfg(not(all(zf_fake, not(target_feature = "crt-static"))))]
fn main() {
    println!("NOT RUN: the allocation and lock gate needs the recording fake and a dynamic glibc build");
}
