// SPDX-License-Identifier: MIT
//! Makes the next filter while the present one plays.
//!
//! A long filter takes seconds to design, more than the ring holds. So what the running stream needs next is made on a thread of its
//! own, one thing at a time, and the worker asks for it until it is there.

use crate::chain::{Front, Music};
use crate::choice::Parts;
use crate::shared::lock;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex};

type Wish = (Arc<Parts>, Music);

#[derive(Default)]
struct State {
    wish: Option<Wish>,
    /// What the last wish came to.
    made: Option<(Wish, Result<Front, String>)>,
    /// What is being made.
    busy: Option<Wish>,
    over: bool,
}

pub(crate) struct Designer(Arc<(Mutex<State>, Condvar)>);

impl Designer {
    /// The thread is let go of and ends by itself: a design under way cannot be cut short, and nobody should wait for it.
    pub fn start() -> std::io::Result<Designer> {
        let shared = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let here = shared.clone();
        std::thread::Builder::new().name("design".into()).spawn(move || {
            let (state, changed) = &*here;
            let mut s = lock(state);
            while !s.over {
                let Some(wish) = s.wish.take() else {
                    s = changed.wait(s).unwrap_or_else(|e| e.into_inner());
                    continue;
                };
                s.busy = Some(wish.clone());
                s.made = None;
                drop(s);
                let front = catch_unwind(AssertUnwindSafe(|| Front::make(&wish.0, wish.1))).unwrap_or_else(|_| Err("a DSP part failed".into()));
                s = lock(state);
                s.busy = None;
                s.made = Some((wish, front));
            }
        })?;
        Ok(Designer(shared))
    }

    fn is(wish: &Wish, parts: &Arc<Parts>, music: Music) -> bool {
        Arc::ptr_eq(&wish.0, parts) && wish.1 == music
    }

    /// Has the front for this choice and this music made, unless it is there already. A newer wish takes the place of one not begun.
    pub fn prepare(&self, parts: &Arc<Parts>, music: Music) {
        let mut s = lock(&self.0.0);
        if ![s.made.as_ref().map(|m| &m.0), s.busy.as_ref(), s.wish.as_ref()].into_iter().flatten().any(|w| Self::is(w, parts, music)) {
            s.wish = Some((parts.clone(), music));
            self.0.1.notify_one();
        }
    }

    /// Once the front is made: whether it came to one, and `fits` says yes to it.
    pub fn look(&self, parts: &Arc<Parts>, music: Music, fits: impl Fn(&Front) -> bool) -> Option<bool> {
        let s = lock(&self.0.0);
        s.made.as_ref().filter(|(w, _)| Self::is(w, parts, music)).map(|(_, front)| front.as_ref().is_ok_and(fits))
    }

    /// The front, once it is made. It can be had once.
    pub fn take(&self, parts: &Arc<Parts>, music: Music) -> Option<Result<Front, String>> {
        let mut s = lock(&self.0.0);
        let ready = s.made.as_ref().is_some_and(|(w, _)| Self::is(w, parts, music));
        s.made.take_if(|_| ready).map(|(_, front)| front)
    }

    /// Puts back what was taken, if nothing newer is there.
    pub fn put_back(&self, parts: &Arc<Parts>, music: Music, front: Front) {
        lock(&self.0.0).made.get_or_insert(((parts.clone(), music), Ok(front)));
    }

    /// Nothing that was wished for is wanted any more: a long filter takes much memory.
    pub fn forget(&self) {
        let mut s = lock(&self.0.0);
        (s.wish, s.made) = (None, None);
    }
}

impl Drop for Designer {
    fn drop(&mut self) {
        lock(&self.0.0).over = true;
        self.0.1.notify_one();
    }
}
