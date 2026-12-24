// SPDX-License-Identifier: MIT
//! Which thread runs on which processor. By default Linux decides. On a machine kept for the host:
//!
//! - the **sender's stream thread** alone on the last one (the engine hands the sender its number and keeps everything else
//!   off it);
//! - the **DSP threads** `dsp-0` and `dsp-1`, one per channel, on those in the middle, as batch work (`SCHED_BATCH`: Linux lets
//!   them run in longer turns);
//! - **everything else** on the first: the main thread is pinned before any other exists, and each inherits it.
//!
//! A processor that does not exist, or that this process may not use, is refused: the host does not start on a plan it cannot
//! carry out.

use crate::config::{CpuSpec, Settings, WorkerSpec};

/// `None` and an empty list: not pinned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub main: Option<usize>,
    pub dsp: Vec<usize>,
    pub output: Option<usize>,
}

/// `cpus` is the sorted list of processors this process may use.
pub fn placement(s: &Settings, cpus: &[usize]) -> Result<Placement, String> {
    let (Some(&first), Some(&last)) = (cpus.first(), cpus.last()) else { return Err("this program may run on no processor".into()) };
    let one = |spec: &CpuSpec| match spec {
        CpuSpec::Any => None,
        CpuSpec::First => Some(first),
        CpuSpec::Last => Some(last),
        CpuSpec::One(n) => Some(*n),
    };
    let (main, output) = (one(&s.main_cpu), one(&s.output_cpu));
    let dsp = match &s.dsp_cpus {
        WorkerSpec::Any => vec![],
        // With one or two processors there is no middle: they share the first.
        WorkerSpec::Middle if cpus.len() <= 2 => vec![first],
        WorkerSpec::Middle => cpus[1..cpus.len() - 1].iter().copied().take(2).collect(),
        WorkerSpec::List(l) => l.clone(),
    };
    let named = main.map(|c| ("main_cpu", c)).into_iter().chain(output.map(|c| ("output_cpu", c))).chain(dsp.iter().map(|c| ("dsp_cpus", *c)));
    for (what, cpu) in named {
        if !cpus.contains(&cpu) {
            return Err(format!("threads.{what}: processor {cpu} is not one of those this program may use, {cpus:?}"));
        }
    }
    if dsp.len() == 2 && dsp[0] == dsp[1] {
        return Err("threads.dsp_cpus names a processor twice".into());
    }
    if main.is_none() && (output.is_some() || !dsp.is_empty()) {
        return Err("threads.main_cpu is needed with output_cpu or dsp_cpus: else all other threads may run on those too".into());
    }
    Ok(Placement { main, dsp, output })
}

/// The processors this process may run on, sorted.
pub fn allowed_cpus() -> Vec<usize> {
    // SAFETY: `set` is a valid, zeroed cpu_set_t of the size passed.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(0, size_of::<libc::cpu_set_t>(), &mut set) != 0 {
            return Vec::new();
        }
        (0..libc::CPU_SETSIZE as usize).filter(|c| libc::CPU_ISSET(*c, &set)).collect()
    }
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Pins thread `tid` (0: the calling thread) to one processor.
pub fn pin(tid: i32, cpu: usize) -> Result<(), i32> {
    if cpu >= libc::CPU_SETSIZE as usize {
        return Err(libc::EINVAL);
    }
    // SAFETY: `set` is a valid cpu_set_t of the size passed.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_SET(cpu, &mut set);
        if libc::sched_setaffinity(tid, size_of::<libc::cpu_set_t>(), &set) == 0 { Ok(()) } else { Err(errno()) }
    }
}

/// Puts thread `tid` on SCHED_BATCH. This needs glibc: musl has only a stub that fails.
pub fn set_batch(tid: i32) -> Result<(), i32> {
    let param = libc::sched_param { sched_priority: 0 };
    // SAFETY: `param` is a valid sched_param.
    if unsafe { libc::sched_setscheduler(tid, libc::SCHED_BATCH, &param) } == 0 { Ok(()) } else { Err(errno()) }
}

/// Every thread of this process as (tid, comm).
pub fn threads() -> Vec<(i32, String)> {
    let mut out = Vec::new();
    if let Ok(dir) = std::fs::read_dir("/proc/self/task") {
        for e in dir.flatten() {
            let Some(tid) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            out.push((tid, comm.trim_end().to_string()));
        }
    }
    out.sort();
    out
}

/// The calling thread gives way to everything else. Not `SCHED_IDLE`: for that Linux leaves the processor's clock low.
pub fn be_nice() {
    // SAFETY: no pointers; the thread's own number, by the Linux rule that niceness belongs to a thread.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 19) };
}

/// The processor time the calling thread has used.
pub fn thread_time() -> std::time::Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a live timespec of ours.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

/// Whether this program may give a thread the priority the sender asks for, tried on a thread of its own.
pub fn may_run_realtime() -> bool {
    let try_it = || {
        let param = libc::sched_param { sched_priority: 99 };
        // SAFETY: `param` is valid; 0 is the calling thread, which ends here.
        unsafe { libc::sched_setscheduler(0, libc::SCHED_FIFO, &param) == 0 }
    };
    std::thread::spawn(try_it).join().unwrap_or(false)
}

/// Pins the DSP threads. With one processor for both, both go there.
pub fn place_dsp(cpus: &[usize]) -> Result<(), String> {
    if cpus.is_empty() {
        return Ok(());
    }
    let mut placed = 0;
    for (tid, comm) in threads() {
        let Some(i) = comm.strip_prefix("dsp-").and_then(|n| n.parse::<usize>().ok()) else { continue };
        let cpu = cpus[i % cpus.len()];
        pin(tid, cpu).map_err(|e| format!("pinning {comm} to processor {cpu}: errno {e}"))?;
        set_batch(tid).map_err(|e| format!("SCHED_BATCH for {comm}: errno {e}"))?;
        placed += 1;
    }
    if placed == cpus.len() { Ok(()) } else { Err(format!("{placed} DSP threads for {} processors", cpus.len())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(threads: &str, cpus: &[usize]) -> Result<Placement, String> {
        let text = format!("[source]\nallow = \"http://192.168.1.10:8878\"\n[output.a]\naddress = \"zeeflow:192.168.1.50:18900\"\nmax_rate_hz = 48000\nbits = 16\n[threads]\n{threads}");
        placement(&Settings::parse(&text).unwrap(), cpus)
    }
    const CLEAN: &str = "main_cpu = \"first\"\ndsp_cpus = \"middle\"\noutput_cpu = \"last\"\n";

    #[test]
    fn by_words() {
        let p = |main, dsp: &[usize], output| Ok(Placement { main: Some(main), dsp: dsp.to_vec(), output: Some(output) });
        assert_eq!(plan(CLEAN, &[0, 1, 2, 3]), p(0, &[1, 2], 3));
        assert_eq!(plan(CLEAN, &[2, 3, 5, 6, 7, 8]), p(2, &[3, 5], 8));
        assert_eq!(plan(CLEAN, &[0, 1, 2]), p(0, &[1], 2));
        assert_eq!(plan(CLEAN, &[0, 1]), p(0, &[0], 1));
        assert_eq!(plan("", &[0, 1]), Ok(Placement { main: None, dsp: vec![], output: None }));
    }

    #[test]
    fn what_cannot_be_is_refused() {
        for (text, why) in [
            ("main_cpu = 9\n", "main_cpu"),
            ("main_cpu = 0\noutput_cpu = 4\n", "output_cpu"),
            ("main_cpu = 0\ndsp_cpus = \"3-4\"\n", "dsp_cpus"),
            ("main_cpu = 0\ndsp_cpus = \"1,1\"\n", "twice"),
            ("output_cpu = 3\n", "main_cpu is needed"),
        ] {
            let e = plan(text, &[0, 1, 2, 3]).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
        }
        assert!(plan("", &[]).is_err());
    }

    #[test]
    fn pin_and_batch_on_this_thread() {
        let cpus = allowed_cpus();
        std::thread::spawn(move || {
            assert_eq!(pin(0, cpus[0]), Ok(()));
            assert_eq!(set_batch(0), Ok(()));
            // SAFETY: plain reads of this thread's own scheduling state.
            unsafe {
                assert_eq!(libc::sched_getscheduler(0), libc::SCHED_BATCH);
                assert_eq!(libc::sched_getcpu() as usize, cpus[0]);
            }
            assert_eq!(pin(0, 5000), Err(libc::EINVAL));
        })
        .join()
        .unwrap();
    }
}
