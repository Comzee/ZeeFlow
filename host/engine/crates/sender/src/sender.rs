// SPDX-License-Identifier: MIT
//! The safe wrapper: `Sender`, `Output`, the `Source` and `Listener` traits.
//!
//! What the wrapper makes impossible (so the engine need not remember it): a control call from a callback (`Error::Thread`, decided
//! before the arguments are looked at, anything is allocated or the library is called), two control calls at once (one lock per sender),
//! a use of a handle after its close or an output that outlives its sender (ownership), a callback after `close` (the callback state is
//! freed only after the library's close succeeded, and leaked when it failed), a panic crossing the boundary (caught, counted, and the
//! stream ended: the next pull answers `End`, whichever callback panicked), a layout mismatch with the library (`Sender::new` checks the
//! API version first), and any write of a volume (the interface has none).
//!
//! Nothing of the wrapper allocates, frees, locks or makes a thread on a callback thread, whatever the callback does with what it was
//! handed. `Output::close` in a callback gives the output back (`Error::Thread`); dropping an output there ends its stream at the next
//! pull and queues it, with three atomic operations, for the sender's cleanup worker: a thread made with the sender (`Sender::new` fails
//! if it cannot be made), which closes and frees it. The sender's next control call does the same if it comes first. (What a callback
//! itself owns and drops, such as the last clone of a `Sender`, is freed where it is dropped; the library call that goes with it is still
//! left to the worker.)

use crate::ffi;
use crate::types::{Error, Event, Format, OutputOptions, Result, Status, check, check_abi_version};
use core::cell::{Cell, UnsafeCell};
use core::ffi::{c_int, c_void};
use core::mem::ManuallyDrop;
use core::ptr::NonNull;
use std::ffi::CString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// What `Source::pull` answers.
pub enum Pull<'a> {
    /// The next block: a whole number of frames, at least one, at most `ZF_MAX_BLOCK_BYTES` (4 MiB), normally the hint.
    /// The slice stays unchanged until the next call of `pull` (the sender may read it until then).
    /// An empty slice gives the stream up: closed without the end mark, the receiver drops what it has, also what it has loaded ahead (`Lost`,
    /// `Reason::BadBlock`). Call `stop` only after that event: a stop that comes first sends the end mark.
    Block(&'a [u8]),
    /// End the stream (the state goes to `Lost` with the reason `SourceEnd`).
    End,
}

/// The engine's side of the pull callback: fills the next block from RAM.
///
/// Called on the stream thread only, one call at a time. It must not block, wait, allocate or call a control function
/// (a control call from here fails with `Error::Thread`). When the engine has nothing to play it returns silence
/// (`Format::fill_silence`: zeros only for PCM): the stream is continuous.
pub trait Source: Send + 'static {
    fn pull(&mut self, hint_bytes: usize) -> Pull<'_>;
}

/// Receives the notifications of state changes, on the event thread, one at a time, in order.
pub trait Listener: Send + 'static {
    fn event(&mut self, event: Event);
}

/// A listener that ignores everything (the events are still counted in the status).
pub struct IgnoreEvents;

impl Listener for IgnoreEvents {
    fn event(&mut self, _event: Event) {}
}

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}
/// True on a thread that is inside a callback of the library: what every control call looks at first.
pub(crate) fn in_callback() -> bool {
    IN_CALLBACK.with(|c| c.get())
}

struct CallbackScope(bool);

impl CallbackScope {
    fn enter() -> CallbackScope {
        CallbackScope(IN_CALLBACK.with(|c| c.replace(true)))
    }
}

impl Drop for CallbackScope {
    fn drop(&mut self) {
        IN_CALLBACK.with(|c| c.set(self.0));
    }
}

/// The state the library's `user` pointer leads to.
struct Shared {
    source: UnsafeCell<Box<dyn Source>>,
    listener: UnsafeCell<Box<dyn Listener>>,
    panics: AtomicU32,
    /// The stream must end: a callback panicked, or the output was dropped where it could not be closed. The next pull
    /// answers `End`.
    ended: AtomicBool,
}

// SAFETY: `source` is touched only by the pull callback and `listener` only by the event callback, each of which the
// interface runs on one thread at a time (the header's "Threads"); the rest is atomics.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}

unsafe extern "C" fn pull_trampoline(user: *mut c_void, hint_bytes: usize, out: *mut ffi::ZfBlock) -> c_int {
    // SAFETY: `user` is the `Shared` the output was opened with, alive until zf_output_close has returned.
    let shared = unsafe { &*(user as *const Shared) };
    let _scope = CallbackScope::enter();
    if shared.ended.load(Ordering::Acquire) {
        return ffi::ZF_PULL_END;
    }
    // SAFETY: only this callback touches `source`, never concurrently (header: "Threads").
    let source = unsafe { &mut *shared.source.get() };
    let answer = catch_unwind(AssertUnwindSafe(|| match source.pull(hint_bytes) {
        Pull::Block(b) => Some((b.as_ptr(), b.len())),
        Pull::End => None,
    }));
    match answer {
        Ok(Some((data, bytes))) => {
            // SAFETY: `out` is the library's block.
            unsafe { *out = ffi::ZfBlock { data: data as *const c_void, bytes } };
            ffi::ZF_PULL_BLOCK
        }
        Ok(None) => ffi::ZF_PULL_END,
        Err(_) => {
            shared.panics.fetch_add(1, Ordering::Relaxed);
            shared.ended.store(true, Ordering::Release);
            ffi::ZF_PULL_END
        }
    }
}

unsafe extern "C" fn event_trampoline(user: *mut c_void, ev: *const ffi::ZfEvent) {
    // SAFETY: as in pull_trampoline.
    let shared = unsafe { &*(user as *const Shared) };
    let _scope = CallbackScope::enter();
    // SAFETY: only this callback touches `listener`, one event at a time (header: "Threads").
    let listener = unsafe { &mut *shared.listener.get() };
    // SAFETY: `ev` is valid for the call.
    let event = Event::from_raw(unsafe { &*ev });
    if catch_unwind(AssertUnwindSafe(|| listener.event(event))).is_err() {
        shared.panics.fetch_add(1, Ordering::Relaxed);
        // a listener that panicked ends the stream like a source that did: at the next pull
        shared.ended.store(true, Ordering::Release);
    }
}

/// One open output's heap state: what the library's `user` pointer leads to (`shared`), the library's handle and the
/// sender it keeps alive. Allocated by `open_output` on a control thread; freed on a control thread or the cleanup
/// worker after the library closed the output, never inside a callback.
struct Core {
    sender: Arc<SenderInner>,
    raw: AtomicPtr<ffi::ZfOutput>,
    shared: Shared,
    /// The link of the cleanup list (`Cleanup::pending`), and of a control call's list of outputs it closed.
    next: AtomicPtr<Core>,
    /// Set by the callback thread that queued this output as its last touch of it: until then nobody frees it.
    handed_over: AtomicBool,
}

/// What a sender's cleanup worker and its callbacks share. Everything a callback does with it is one atomic operation.
struct Cleanup {
    /// Outputs dropped inside a callback, where the header forbids the close: a push-only stack that the worker
    /// or the next control call takes whole.
    pending: AtomicPtr<Core>,
    /// A sender whose last handle was dropped inside a callback: the worker destroys it.
    destroy: AtomicPtr<ffi::ZfSender>,
    quit: AtomicBool,
    /// The worker runs: its thread's own start (which allocates) is over.
    running: AtomicBool,
}

impl Cleanup {
    /// Takes every queued output and closes it. `control` must be held. Returns the list of the closed ones (linked by
    /// `next`), which the caller frees after it has released the control lock (a source may own other outputs).
    fn close_pending(&self) -> *mut Core {
        let mut node = self.pending.swap(core::ptr::null_mut(), Ordering::AcqRel);
        let mut closed: *mut Core = core::ptr::null_mut();
        while !node.is_null() {
            // SAFETY: a queued output is alive until this function, which took it off the list, lets go of it.
            let core = unsafe { &*node };
            // the callback thread that queued it may be between its push and its last touch (two instructions): this
            // thread is not a real-time one and can let it finish
            while !core.handed_over.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
            let next = core.next.load(Ordering::Acquire);
            // SAFETY: a live output of this sender, closed once, under the control lock.
            let rc = unsafe { ffi::zf_output_close(core.raw.load(Ordering::Acquire)) };
            if rc == ffi::ZF_OK {
                core.next.store(closed, Ordering::Release);
                closed = node;
            }
            // else: the library may still call back, so the state is kept alive for good rather than freed
            node = next;
        }
        closed
    }
}

/// Frees a list of closed outputs (see `close_pending`). No lock may be held: the sources and listeners are dropped here.
fn free_closed(mut node: *mut Core) {
    while !node.is_null() {
        // SAFETY: the library returned ZF_OK from close for this output: no callback runs or will run, and the list
        // owns the allocation `open_output` made.
        let core = unsafe { Box::from_raw(node) };
        node = core.next.load(Ordering::Acquire);
        drop(core);
    }
}

fn cleanup_worker(cleanup: Arc<Cleanup>, control: Arc<Mutex<()>>) {
    cleanup.running.store(true, Ordering::Release);
    loop {
        if !cleanup.pending.load(Ordering::Acquire).is_null() {
            let closed = {
                let _lock = control.lock().unwrap_or_else(|e| e.into_inner());
                cleanup.close_pending()
            };
            free_closed(closed); // may drop the sender's last handle: then `quit` is set when this returns
        }
        if cleanup.quit.load(Ordering::Acquire) {
            let raw = cleanup.destroy.swap(core::ptr::null_mut(), Ordering::AcqRel);
            if !raw.is_null() {
                // SAFETY: the sender's last handle was dropped inside a callback, which left the destroy to this thread.
                unsafe { ffi::zf_sender_destroy(raw) };
            }
            return;
        }
        if cleanup.pending.load(Ordering::Acquire).is_null() {
            std::thread::park(); // an unpark that came before this is kept: nothing is missed
        }
    }
}

struct SenderInner {
    raw: *mut ffi::ZfSender,
    /// The one control lock of the sender: the library wants one control call at a time.
    control: Arc<Mutex<()>>,
    cleanup: Arc<Cleanup>,
    /// The cleanup worker, made with the sender on a control thread so that nothing has to be made inside a callback.
    worker: Option<std::thread::JoinHandle<()>>,
}

// SAFETY: the raw pointer is used only through `control()`, which serializes every control call.
unsafe impl Send for SenderInner {}
unsafe impl Sync for SenderInner {}

impl Drop for SenderInner {
    fn drop(&mut self) {
        // Every output holds an Arc of this, so none is open now and nothing is queued.
        let worker = self.worker.take().expect("the worker lives as long as the sender");
        if in_callback() {
            // The last handle was dropped inside a callback (of another sender's output): no destroy here. The
            // worker does it and ends; nobody joins it.
            self.cleanup.destroy.store(self.raw, Ordering::Release);
            self.cleanup.quit.store(true, Ordering::Release);
            worker.thread().unpark();
            return;
        }
        // SAFETY: `raw` is a live sender no output and no other call refers to.
        unsafe { ffi::zf_sender_destroy(self.raw) };
        self.cleanup.quit.store(true, Ordering::Release);
        worker.thread().unpark();
        if worker.thread().id() != std::thread::current().id() {
            let _ = worker.join();
        }
        // else: this is the worker itself, freeing the last output of the sender; it ends when it returns
    }
}

struct ControlGuard<'a> {
    lock: Option<MutexGuard<'a, ()>>,
    /// The outputs this call closed for callbacks that had dropped them: freed after the lock is released.
    closed: *mut Core,
}

impl Drop for ControlGuard<'_> {
    fn drop(&mut self) {
        drop(self.lock.take());
        free_closed(self.closed);
    }
}

impl SenderInner {
    /// Enters a control call: refused inside a callback before anything else is done, then the sender's lock, then the
    /// closes that callbacks left behind.
    fn control(&self) -> Result<ControlGuard<'_>> {
        if in_callback() {
            return Err(Error::Thread);
        }
        let lock = self.control.lock().unwrap_or_else(|e| e.into_inner());
        let closed = self.cleanup.close_pending();
        Ok(ControlGuard { lock: Some(lock), closed })
    }
}

/// A sender. Cloning shares it; it is destroyed when the last clone and every output are gone.
#[derive(Clone)]
pub struct Sender {
    inner: Arc<SenderInner>,
}

impl Sender {
    /// Touches no network.
    pub fn new() -> Result<Sender> {
        // SAFETY: a valid out pointer.
        Sender::create(|out| unsafe { ffi::zf_sender_create(out) })
    }

    /// Makes the sender with `make` (the library's create call, or the fake's) and its cleanup worker.
    pub(crate) fn create(make: impl FnOnce(*mut *mut ffi::ZfSender) -> c_int) -> Result<Sender> {
        if in_callback() {
            return Err(Error::Thread);
        }
        // the header's layouts are for one API version: nothing else is called before the library says it is that one
        check_abi_version(library_api_version())?;
        // The worker first: a sender never exists without the thread that closes what callbacks drop.
        let cleanup = Arc::new(Cleanup {
            pending: AtomicPtr::new(core::ptr::null_mut()),
            destroy: AtomicPtr::new(core::ptr::null_mut()),
            quit: AtomicBool::new(false),
            running: AtomicBool::new(false),
        });
        let control = Arc::new(Mutex::new(()));
        let worker = {
            let (cleanup, control) = (cleanup.clone(), control.clone());
            std::thread::Builder::new().name("sender-cleanup".into()).spawn(move || cleanup_worker(cleanup, control)).map_err(|_| Error::NoMem)?
        };
        // Wait for it to run: the start of a thread allocates, and a sender that exists has nothing left to set up
        // (the engine's no-allocation window starts when this returns).
        while !cleanup.running.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        let mut raw: *mut ffi::ZfSender = core::ptr::null_mut();
        if let Err(e) = check(make(&mut raw)) {
            cleanup.quit.store(true, Ordering::Release);
            worker.thread().unpark();
            let _ = worker.join();
            return Err(e);
        }
        Ok(Sender { inner: Arc::new(SenderInner { raw, control, cleanup, worker: Some(worker) }) })
    }

    /// Opens an output on a receiver's endpoint, "zeeflow:<IPv4>:<port>[?pace=<bytes/s>]"; nothing is sent before `start`. The output
    /// holds this sender. Inside a callback: `Error::Thread`, before the arguments are looked at or anything is allocated.
    pub fn open_output(
        &self,
        endpoint: &str,
        options: &OutputOptions,
        source: impl Source,
        listener: impl Listener,
    ) -> Result<Output> {
        if in_callback() {
            return Err(Error::Thread);
        }
        let endpoint = CString::new(endpoint).map_err(|_| Error::Arg)?;
        let options = options.to_raw();
        let core = Box::new(Core {
            sender: self.inner.clone(),
            raw: AtomicPtr::new(core::ptr::null_mut()),
            shared: Shared {
                source: UnsafeCell::new(Box::new(source)),
                listener: UnsafeCell::new(Box::new(listener)),
                panics: AtomicU32::new(0),
                ended: AtomicBool::new(false),
            },
            next: AtomicPtr::new(core::ptr::null_mut()),
            handed_over: AtomicBool::new(false),
        });
        // `core` holds the caller's source and listener, which may own other outputs of this sender: on any failure it is
        // dropped after the control guard, never under it (their drop takes the control lock).
        let opened = {
            let _g = self.inner.control()?;
            // the library copies the callbacks and the options: both may go out of scope when it returns
            let callbacks = ffi::ZfCallbacks {
                struct_size: core::mem::size_of::<ffi::ZfCallbacks>() as u32,
                reserved: 0,
                pull: Some(pull_trampoline),
                event: Some(event_trampoline),
                user: &core.shared as *const Shared as *mut c_void,
            };
            let mut raw: *mut ffi::ZfOutput = core::ptr::null_mut();
            // SAFETY: valid pointers for the call; `core` stays where it is, alive until the output is closed.
            check(unsafe { ffi::zf_output_open(self.inner.raw, endpoint.as_ptr(), &options, &callbacks, &mut raw) }).map(|()| raw)
        };
        let raw = opened?;
        core.raw.store(raw, Ordering::Release);
        // SAFETY: Box::into_raw is never null.
        Ok(Output { core: unsafe { NonNull::new_unchecked(Box::into_raw(core)) } })
    }

    #[cfg(zf_fake)]
    pub(crate) fn raw(&self) -> *mut ffi::ZfSender {
        self.inner.raw
    }
}

/// One output on one endpoint. Dropping it stops and closes it.
///
/// Dropping it inside a callback (where the header forbids the close) does three atomic operations and nothing else:
/// its stream is marked to end at the next pull, the output is queued for the sender's cleanup worker, and the worker
/// is woken. No allocation, no lock, no thread is made there.
pub struct Output {
    core: NonNull<Core>,
}

// SAFETY: the library's output handle may be used from any one thread at a time (control calls are serialized by the
// sender's lock; `status` is allowed from any thread).
unsafe impl Send for Output {}
unsafe impl Sync for Output {}

impl Output {
    fn core(&self) -> &Core {
        // SAFETY: the allocation lives until this output is closed or handed to the cleanup worker, both of which end
        // the `Output`.
        unsafe { self.core.as_ref() }
    }

    fn raw(&self) -> *mut ffi::ZfOutput {
        self.core().raw.load(Ordering::Acquire)
    }

    /// The format and frame rate of the next stream. `Error::State` while started or lost (stop first: another format is another stream),
    /// `Error::Format` for a rate the format does not have.
    pub fn set_format(&mut self, format: Format, rate_hz: u32) -> Result<()> {
        let core = self.core();
        let _g = core.sender.control()?;
        // SAFETY: a live output.
        check(unsafe { ffi::zf_output_set_format(self.raw(), format.code(), rate_hz) })
    }

    /// Connects and plays. The stream thread may call `Source::pull` before this returns, so the source must be ready.
    pub fn start(&mut self) -> Result<()> {
        let core = self.core();
        let _g = core.sender.control()?;
        // SAFETY: a live output.
        check(unsafe { ffi::zf_output_start(self.raw()) })
    }

    /// Ends the stream and waits for the stream thread to end; also returns a lost stream to the configured state.
    pub fn stop(&mut self) -> Result<()> {
        let core = self.core();
        let _g = core.sender.control()?;
        // SAFETY: a live output.
        check(unsafe { ffi::zf_output_stop(self.raw()) })
    }

    /// A snapshot of the counters: any thread, never blocks, also from a callback.
    pub fn status(&self) -> Result<Status> {
        let mut raw = ffi::ZfOutputStatus::default();
        // SAFETY: a live output and a valid out pointer.
        check(unsafe { ffi::zf_output_get_status(self.raw(), &mut raw) })?;
        Ok(Status::from_raw(&raw))
    }

    /// Callbacks that panicked (each was caught and the stream ended).
    pub fn panics(&self) -> u32 {
        self.core().shared.panics.load(Ordering::Relaxed)
    }

    /// Stops if started, ends the event thread and frees the endpoint. When it returns `Ok` no callback runs again. A
    /// failure gives the output back in the error, still open and untouched (the header: only a close that returns
    /// ZF_OK ends the handle): inside a callback that is `Error::Thread`, decided before anything else is done.
    pub fn close(self) -> std::result::Result<(), CloseFailed> {
        if in_callback() {
            return Err(CloseFailed { error: Error::Thread, output: self });
        }
        let this = ManuallyDrop::new(self);
        // SAFETY: `this` is never dropped: on success the allocation is freed by close_core, on failure the output is
        // rebuilt from the same pointer.
        match unsafe { close_core(this.core) } {
            Ok(()) => Ok(()),
            Err(error) => Err(CloseFailed { error, output: ManuallyDrop::into_inner(this) }),
        }
    }

    #[cfg(zf_fake)]
    pub(crate) fn raw_output(&self) -> *mut ffi::ZfOutput {
        self.raw()
    }
}

/// Closes the output in the library and, when that succeeded, frees its state (after the control lock is released: the
/// source and the listener may own other outputs). Not inside a callback.
///
/// # Safety
/// `core` is a live output's allocation that the caller owns; after `Ok` it is gone.
unsafe fn close_core(core: NonNull<Core>) -> Result<()> {
    {
        // SAFETY: alive by the caller's promise.
        let c = unsafe { core.as_ref() };
        let _g = c.sender.control()?;
        // SAFETY: a live output.
        check(unsafe { ffi::zf_output_close(c.raw.load(Ordering::Acquire)) })?;
    }
    // The library returned ZF_OK from close: no callback runs or will run.
    // SAFETY: the allocation `open_output` made, owned by the caller.
    drop(unsafe { Box::from_raw(core.as_ptr()) });
    Ok(())
}

/// A close that did not happen: why, and the output, still open.
pub struct CloseFailed {
    pub error: Error,
    pub output: Output,
}

impl core::fmt::Debug for CloseFailed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "CloseFailed({:?})", self.error)
    }
}

impl core::fmt::Display for CloseFailed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "the output was not closed: {}", self.error)
    }
}

impl std::error::Error for CloseFailed {}

impl From<CloseFailed> for Error {
    fn from(c: CloseFailed) -> Error {
        c.error
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if in_callback() {
            // Not here, and nothing that could make this thread wait or touch the heap: end the stream at its
            // next pull, queue the output for the cleanup worker and wake it.
            let node = self.core.as_ptr();
            // SAFETY: the allocation is alive until `handed_over` is set, which is this thread's last touch of it.
            let core = unsafe { &*node };
            core.shared.ended.store(true, Ordering::Release);
            let cleanup = &core.sender.cleanup;
            let mut head = cleanup.pending.load(Ordering::Relaxed);
            loop {
                core.next.store(head, Ordering::Relaxed);
                match cleanup.pending.compare_exchange_weak(head, node, Ordering::AcqRel, Ordering::Relaxed) {
                    Ok(_) => break,
                    Err(h) => head = h,
                }
            }
            if let Some(worker) = core.sender.worker.as_ref() {
                worker.thread().unpark();
            }
            core.handed_over.store(true, Ordering::Release);
            return;
        }
        // SAFETY: this output owns the allocation. When the close fails the library may still call back: the state
        // is then kept alive for good rather than freed.
        let _ = unsafe { close_core(self.core) };
    }
}

/// The version of the linked library (the caller compares it with `ffi::ZF_SENDER_API_VERSION`).
pub fn library_api_version() -> u32 {
    // SAFETY: no arguments.
    unsafe { ffi::zf_api_version() }
}
