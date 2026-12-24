// SPDX-License-Identifier: MIT
//! Handles that go away where a callback has them: every safe method called from inside each callback, outputs and senders dropped there, a
//! source that owns another output.
#![cfg(zf_fake)]

mod common;

use common::*;
use engine_sender::{Error, Event, EventKind, Format, IgnoreEvents, Listener, Output, Pull, Reason, Sender, Source, State};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

type Slot = Arc<Mutex<Option<Output>>>;
type Notes = Arc<Mutex<Vec<(&'static str, Option<Error>)>>>;

/// Calls every safe method that is a control call, once, and notes what each answered.
fn try_everything(sender: &Sender, slot: &mut Option<Output>, notes: &Notes) {
    let fake = sender.fake();
    let mut out = slot.take().expect("the caller saw the output in the slot");
    let serial = out.serial();
    let mut n = vec![
        ("Sender::new", Sender::new().err()),
        ("open_output", sender.open_output(B, &PLAIN, silence(), IgnoreEvents).err()),
        ("open_output with a bad endpoint", sender.open_output("bad\0endpoint", &PLAIN, silence(), IgnoreEvents).err()),
        ("set_format", out.set_format(Format::PcmS32, 44_100).err()),
        ("start", out.start().err()),
        ("stop", out.stop().err()),
        ("fake.advance", fake.advance(0).err()),
        ("fake.drop_connection", fake.drop_connection(serial, Reason::ReceiverLost).err()),
    ];
    assert!(out.status().is_ok(), "the status is allowed anywhere");
    match out.close() {
        Ok(()) => n.push(("close", None)),
        Err(failed) => {
            n.push(("close", Some(failed.error)));
            *slot = Some(failed.output); // given back, still open
        }
    }
    notes.lock().unwrap().extend(n);
}

struct Prober(Sender, Slot, Notes, bool, Vec<u8>);
impl Source for Prober {
    fn pull(&mut self, hint: usize) -> Pull<'_> {
        // never waits: while another thread has the slot, the next pull tries again
        if let (false, Ok(mut slot)) = (self.3, self.1.try_lock()) {
            if slot.is_some() {
                self.3 = true;
                try_everything(&self.0, &mut slot, &self.2);
            }
        }
        self.4.resize(hint, 0);
        Pull::Block(&self.4)
    }
}
struct ProbeListener(Sender, Slot, Notes);
impl Listener for ProbeListener {
    fn event(&mut self, e: Event) {
        if e.kind == EventKind::Connected {
            // waits until `start` has returned (the control thread holds the slot through it)
            try_everything(&self.0, &mut self.1.lock().unwrap(), &self.2);
        }
    }
}

#[test]
fn every_control_call_from_each_callback_is_refused_and_the_stream_goes_on() {
    let sender = fake_sender();
    let (slot, pulls, events) = (Slot::default(), Notes::default(), Notes::default());
    let source = Prober(sender.clone(), slot.clone(), pulls.clone(), false, Vec::new());
    let mut out = sender.open_output(A, &PLAIN, source, ProbeListener(sender.clone(), slot.clone(), events.clone())).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    {
        let mut guard = slot.lock().unwrap();
        guard.insert(out).start().unwrap(); // the first pulls find the slot taken and leave it
    }
    until("the listener ran", || !events.lock().unwrap().is_empty());
    until("a pull ran with the output in reach", || {
        sender.fake().advance(100 * MS).unwrap();
        !pulls.lock().unwrap().is_empty()
    });
    for notes in [pulls, events] {
        let notes = notes.lock().unwrap();
        assert_eq!(notes.len(), 9);
        assert!(notes.iter().all(|(_, e)| *e == Some(Error::Thread)), "{notes:?}");
    }
    let out = slot.lock().unwrap().take().expect("both callbacks gave the output back");
    let st = out.status().unwrap();
    assert_eq!((st.state, st.connects, st.disconnects), (State::Started, 1, 0));
    let names: Vec<_> = sender.fake().calls().into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["open", "set_format", "start"], "the wrapper refused each before the library was called");
    out.close().unwrap();
}

/// Drops whatever is in the slot when the stream connects (once `start` has returned: it holds the slot).
struct Dropper<T: Send + 'static>(Arc<Mutex<Option<T>>>);
impl<T: Send + 'static> Listener for Dropper<T> {
    fn event(&mut self, e: Event) {
        if e.kind == EventKind::Connected {
            drop(self.0.lock().unwrap().take());
        }
    }
}

/// Silence that says when it is freed.
struct Freed(Arc<AtomicBool>, Vec<u8>);
impl Drop for Freed {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}
impl Source for Freed {
    fn pull(&mut self, hint: usize) -> Pull<'_> {
        self.1.resize(hint, 0);
        Pull::Block(&self.1)
    }
}

#[test]
fn an_output_dropped_in_another_outputs_callback_is_closed_by_the_cleanup_worker() {
    let sender = fake_sender();
    let freed = Arc::new(AtomicBool::new(false));
    let victim = sender.open_output(B, &PLAIN, Freed(freed.clone(), Vec::new()), IgnoreEvents).unwrap();
    let serial = victim.serial();
    let mut out = sender.open_output(A, &PLAIN, silence(), Dropper(Arc::new(Mutex::new(Some(victim))))).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    // no control call is made from here on: only the worker can close the victim and free its source
    until("the dropped output was closed and freed", || freed.load(Ordering::Acquire));
    assert_eq!(sender.fake().calls().iter().filter(|c| c.name == "close" && c.serial == serial && c.result.is_ok()).count(), 1, "closed once");
    out.close().unwrap();
}

#[test]
fn an_output_dropped_in_its_own_callback_ends_its_stream_and_frees_its_endpoint() {
    let sender = fake_sender();
    let slot = Slot::default();
    let mut out = sender.open_output(A, &PLAIN, silence(), Dropper(slot.clone())).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    let serial = out.serial();
    slot.lock().unwrap().insert(out).start().unwrap();
    until("the listener dropped the output", || slot.lock().unwrap().is_none());
    // a control call closes what a callback dropped, if the worker has not yet
    let mut again = Err(Error::State);
    until("the endpoint opens again", || {
        again = sender.open_output(A, &PLAIN, silence(), IgnoreEvents).map(drop);
        again != Err(Error::State)
    });
    assert_eq!(again, Ok(()));
    let sent = sender.fake().block_count(serial).unwrap();
    sender.fake().advance(SEC).unwrap();
    assert_eq!(sender.fake().block_count(serial).unwrap(), sent, "the dropped output pulled no more");
}

#[test]
fn the_last_output_dropped_in_its_own_callback_takes_the_sender_down_on_the_worker() {
    let freed = Arc::new(AtomicBool::new(false));
    let slot = Slot::default();
    {
        let sender = fake_sender();
        let mut out = sender.open_output(A, &PLAIN, Freed(freed.clone(), Vec::new()), Dropper(slot.clone())).unwrap();
        out.set_format(Format::PcmS32, 44_100).unwrap();
        let mut guard = slot.lock().unwrap();
        guard.insert(out).start().unwrap();
        drop(sender); // the output holds the last reference when the listener gets the slot
    }
    until("the worker closed the output and freed its source", || freed.load(Ordering::Acquire));
}

#[test]
fn the_last_handle_of_a_sender_can_be_dropped_in_a_callback() {
    let sender = fake_sender();
    let slot = Arc::new(Mutex::new(Some(fake_sender())));
    let mut out = sender.open_output(A, &PLAIN, silence(), Dropper(slot.clone())).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    until("the listener dropped the sender", || slot.lock().unwrap().is_none());
    out.close().unwrap();
}

#[test]
fn an_output_holds_its_sender_and_dropping_it_stops_the_stream() {
    let sender = fake_sender();
    let keep = sender.clone();
    let log = EventLog::default();
    let mut out = sender.open_output(A, &PLAIN, silence(), log.clone()).unwrap();
    out.set_format(Format::PcmS32, 44_100).unwrap();
    out.start().unwrap();
    drop(sender);
    keep.fake().advance(0).unwrap();
    assert_eq!(out.status().unwrap().state, State::Started, "the output works on with its sender handle dropped");
    drop(out);
    assert_eq!(log.events().last().map(|e| (e.kind, e.reason)), Some((EventKind::Disconnected, Reason::LocalStop)), "delivered before the drop returned");
    keep.open_output(A, &PLAIN, silence(), IgnoreEvents).unwrap();
}

struct Owner(#[allow(dead_code)] Output);
impl Source for Owner {
    fn pull(&mut self, _hint: usize) -> Pull<'_> {
        Pull::End
    }
}

#[test]
fn a_failed_open_drops_the_callers_source_without_holding_the_control_lock() {
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let sender = fake_sender();
        let owned = sender.open_output(A, &PLAIN, silence(), IgnoreEvents).unwrap();
        // the open fails, and the source it drops owns `owned`, whose close takes the control lock
        tx.send(sender.open_output("zeeflow:nowhere", &PLAIN, Owner(owned), IgnoreEvents).err()).unwrap();
        sender.open_output(A, &PLAIN, silence(), IgnoreEvents).expect("the owned output was closed by that drop");
    });
    let err = rx.recv_timeout(Duration::from_secs(10)).expect("deadlock: the failed open dropped the source under the control lock");
    assert_eq!(err, Some(Error::Arg));
    worker.join().unwrap();
}
