// SPDX-License-Identifier: MIT
//! Stand-in for the host program, so that the tests of the VM image can look inside the VM. It plays nothing.
//!
//! It takes the program's place behind the image's interface (`/host/zeeflow-host --config <file>`) and does the
//! system-facing things a host program does:
//!   - thread placement: the output thread SCHED_FIFO alone on the last vCPU, DSP workers (SCHED_BATCH) one per middle
//!     vCPU, everything else on the first;
//!   - a control listener on TCP port 18800 that answers `GET /v1/info` (with the image id) and `GET /v1/status`, a small
//!     piece of player/control-api.md, without a token.
//!
//! The listener serves at most `MAX_CLIENTS` connections and drops an idle one after a deadline.
//!
//! Test knobs, off unless the config's `[standin]` section turns them on: `GET /standin/report` (a JSON self-report) and
//! `POST /standin/exit`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Control clients served at once; one more is closed at once. With mlockall(MCL_FUTURE) every
/// client thread's stack is locked RAM, and the guest has no swap and no disk.
const MAX_CLIENTS: usize = 8;
/// A client thread's stack: the handler needs little, the default 2 MiB would all be locked.
const CLIENT_STACK: usize = 256 * 1024;

type Config = BTreeMap<String, String>;

/// The subset of TOML its config uses: `[section]`, `key = value`, `#` comments.
fn parse_config(text: &str) -> Config {
    let mut out = Config::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.split_once('#').map_or(line, |(a, _)| a).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s.trim().to_string();
        } else if let Some((k, v)) = line.split_once('=') {
            out.insert(format!("{section}.{}", k.trim()), v.trim().trim_matches('"').to_string());
        }
    }
    out
}

fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// The raw system calls: musl's sched_setscheduler(), sched_getscheduler() and sched_getparam() are
/// stubs that answer ENOSYS (Linux applies them to one thread, POSIX means the process), and the
/// stand-in is a static musl binary. Thread id 0 is the calling thread.
fn set_policy(policy: i32, priority: i32) -> i32 {
    let mut p: libc::sched_param = unsafe { std::mem::zeroed() };
    p.sched_priority = priority;
    if unsafe { libc::syscall(libc::SYS_sched_setscheduler, 0, policy, &p) } == 0 { 0 } else { errno() }
}

fn gettid() -> i32 {
    unsafe { libc::syscall(libc::SYS_gettid) as i32 }
}

struct ThreadInfo {
    name: String,
    tid: i32,
    setup_errno: i32,
}

struct Shared {
    threads: Mutex<Vec<ThreadInfo>>,
    clients: AtomicUsize,
    refused: AtomicU64,
    start_uptime: String,
    mlockall_errno: i32,
    config: Config,
    config_path: String,
}

fn allowed_cpus() -> Vec<usize> {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::sched_getaffinity(0, size_of::<libc::cpu_set_t>(), &mut set);
        (0..libc::CPU_SETSIZE as usize).filter(|c| libc::CPU_ISSET(*c, &set)).collect()
    }
}

/// Pins the calling thread to one CPU; 0 or the errno. A thread may move to any CPU of the VM,
/// also one outside the mask it was started with.
fn pin(cpu: usize) -> i32 {
    if cpu >= libc::CPU_SETSIZE as usize {
        return libc::EINVAL;
    }
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_SET(cpu, &mut set);
        if libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set) == 0 { 0 } else { errno() }
    }
}

/// Which thread runs where (`[threads]` of the config). The default: the output thread alone on the last vCPU (the one that
/// the VM definition gives real-time priority on the physical machine), the DSP workers one per middle vCPU, and everything
/// else (the main thread, the control clients) on the first.
#[derive(Debug, PartialEq)]
struct Placement {
    main: usize,
    workers: Vec<usize>,
    output: usize,
}

fn cpu_list(text: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in text.split(',') {
        match part.trim().split_once('-') {
            Some((a, b)) => out.extend(a.trim().parse::<usize>().ok()?..=b.trim().parse::<usize>().ok()?),
            None => out.push(part.trim().parse().ok()?),
        }
    }
    (!out.is_empty()).then_some(out)
}

/// `cpus` is the sorted list of CPUs the program may use. `None` when a setting cannot be read.
fn placement(config: &Config, cpus: &[usize]) -> Option<Placement> {
    let (first, last) = (*cpus.first()?, *cpus.last()?);
    let get = |key: &str, default: &'static str| config.get(key).map_or(default, |v| v.as_str()).to_string();
    let main = match get("threads.main_cpu", "first").as_str() {
        "first" => first,
        n => n.parse().ok()?,
    };
    let output = match get("threads.output_cpu", "last").as_str() {
        "last" => last,
        n => n.parse().ok()?,
    };
    let workers = match get("threads.worker_cpus", "middle").as_str() {
        // With one or two CPUs there is no middle: the workers share the first.
        "middle" if cpus.len() <= 2 => vec![first],
        "middle" => cpus[1..cpus.len() - 1].to_vec(),
        list => cpu_list(list)?,
    };
    Some(Placement { main, workers, output })
}

/// One DSP worker: pinned to its own CPU, SCHED_BATCH (it computes in long runs and never needs to interrupt anybody), then parked.
fn worker(shared: Arc<Shared>, cpu: usize, ready: mpsc::Sender<()>) {
    let mut err = pin(cpu);
    let e = set_policy(libc::SCHED_BATCH, 0);
    if e != 0 {
        err = e;
    }
    shared.threads.lock().unwrap().push(ThreadInfo { name: format!("dsp{cpu}"), tid: gettid(), setup_errno: err });
    let _ = ready.send(());
    loop {
        std::thread::park();
    }
}

/// The output thread: pinned to its own CPU, SCHED_FIFO 99 as the ZeeFlow sender's stream thread, then parked.
fn output(shared: Arc<Shared>, cpu: usize, ready: mpsc::Sender<()>) {
    let mut err = pin(cpu);
    let e = set_policy(libc::SCHED_FIFO, 99);
    if e != 0 {
        err = e;
    }
    shared.threads.lock().unwrap().push(ThreadInfo { name: "output".into(), tid: gettid(), setup_errno: err });
    let _ = ready.send(());
    loop {
        std::thread::park();
    }
}

fn sched_of(tid: i32) -> (i32, i32, Vec<usize>) {
    unsafe {
        let policy = libc::syscall(libc::SYS_sched_getscheduler, tid) as i32;
        let mut p: libc::sched_param = std::mem::zeroed();
        p.sched_priority = -1;
        libc::syscall(libc::SYS_sched_getparam, tid, &mut p);
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::sched_getaffinity(tid, size_of::<libc::cpu_set_t>(), &mut set);
        let cpus = (0..libc::CPU_SETSIZE as usize).filter(|c| libc::CPU_ISSET(*c, &set)).collect();
        (policy, p.sched_priority, cpus)
    }
}

fn walk(dir: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let ps = p.to_string_lossy().into_owned();
        if matches!(ps.as_str(), "/proc" | "/sys" | "/dev") {
            out.push(format!("{ps}/ (mount point)"));
            continue;
        }
        let Ok(md) = fs::symlink_metadata(&p) else { continue };
        use std::os::unix::fs::MetadataExt;
        if md.is_dir() {
            out.push(format!("{ps}/ {:o}", md.mode() & 0o7777));
            walk(&ps, out);
        } else {
            out.push(format!("{ps} {:o} {}", md.mode() & 0o7777, md.len()));
        }
    }
}

fn write_probe(dir: &str) -> String {
    let path = format!("{dir}/.standin-write-probe");
    match fs::File::create(&path) {
        Ok(_) => {
            let _ = fs::remove_file(&path);
            "WRITABLE".into()
        }
        Err(e) => format!("refused ({})", e.raw_os_error().unwrap_or(0)),
    }
}

/// The self-report the image tests read: what the VM looks like from the program's seat.
fn report(shared: &Shared) -> String {
    let mut o = String::from("{");
    let mut field = |k: &str, v: String| {
        if o.len() > 1 {
            o.push(',');
        }
        o.push_str(&format!("{}:{}", js(k), v));
    };
    field("standin", js(env!("CARGO_PKG_VERSION")));
    field("release", js(&read("/etc/zeeflow-vm/release")));
    field("variant", js(&std::env::var("ZEEFLOW_VM_VARIANT").unwrap_or_default()));
    field("pid", std::process::id().to_string());
    field("uid", unsafe { libc::getuid() }.to_string());
    field("gid", unsafe { libc::getgid() }.to_string());
    field("proc_status", js(&read("/proc/self/status")));
    field("uptime_at_start", js(shared.start_uptime.trim()));
    field("uptime_now", js(read("/proc/uptime").trim()));
    field("cmdline", js(read("/proc/cmdline").trim()));
    field("hostname", js(read("/proc/sys/kernel/hostname").trim()));
    field("cpus_online", js(read("/sys/devices/system/cpu/online").trim()));
    field("clocksource", js(read("/sys/devices/system/clocksource/clocksource0/current_clocksource").trim()));
    field("sched_rt_runtime_us", js(read("/proc/sys/kernel/sched_rt_runtime_us").trim()));
    field("mlockall_errno", shared.mlockall_errno.to_string());
    field("control_clients", shared.clients.load(Ordering::SeqCst).to_string());
    field("control_refused", shared.refused.load(Ordering::SeqCst).to_string());
    field("control_max_clients", MAX_CLIENTS.to_string());

    let threads: Vec<String> = shared
        .threads
        .lock()
        .unwrap()
        .iter()
        .map(|t| {
            let (policy, prio, cpus) = sched_of(t.tid);
            let cpus: Vec<String> = cpus.iter().map(|c| c.to_string()).collect();
            format!(
                "{{\"name\":{},\"tid\":{},\"setup_errno\":{},\"policy\":{},\"priority\":{},\"cpus\":[{}]}}",
                js(&t.name),
                t.tid,
                t.setup_errno,
                policy,
                prio,
                cpus.join(",")
            )
        })
        .collect();
    field("threads", format!("[{}]", threads.join(",")));

    // Every thread of this process as the kernel shows it in /proc: name, allowed CPUs, scheduling
    // policy and real-time priority (fields 41 and 40 of the task's stat). The tests judge these,
    // not the stand-in's own bookkeeping above.
    let mut tasks = Vec::new();
    if let Ok(rd) = fs::read_dir("/proc/self/task") {
        for e in rd.flatten() {
            let dir = e.path().to_string_lossy().into_owned();
            let status = read(&format!("{dir}/status"));
            let allowed = status.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:")).unwrap_or("").trim().to_string();
            let stat = read(&format!("{dir}/stat"));
            let after: Vec<&str> = stat.rsplit_once(')').map_or("", |(_, rest)| rest).split_whitespace().collect();
            tasks.push(format!(
                "{{\"tid\":{},\"comm\":{},\"cpus_allowed\":{},\"policy\":{},\"rt_priority\":{}}}",
                e.file_name().to_string_lossy(),
                js(read(&format!("{dir}/comm")).trim()),
                js(&allowed),
                after.get(38).copied().unwrap_or("-1"),
                after.get(37).copied().unwrap_or("-1")
            ));
        }
    }
    field("tasks", format!("[{}]", tasks.join(",")));

    let mut procs = Vec::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let cmdline = read(&format!("/proc/{name}/cmdline")).replace('\0', " ");
            if cmdline.is_empty() {
                continue; // a kernel thread
            }
            procs.push(format!(
                "{{\"pid\":{name},\"comm\":{},\"cmdline\":{}}}",
                js(read(&format!("/proc/{name}/comm")).trim()),
                js(cmdline.trim())
            ));
        }
    }
    field("user_processes", format!("[{}]", procs.join(",")));

    for (k, p) in [
        ("mounts", "/proc/mounts"),
        ("meminfo", "/proc/meminfo"),
        ("net_tcp", "/proc/net/tcp"),
        ("net_tcp6", "/proc/net/tcp6"),
        ("net_udp", "/proc/net/udp"),
        ("net_udp6", "/proc/net/udp6"),
        ("if_inet6", "/proc/net/if_inet6"),
        ("route", "/proc/net/route"),
        ("fib_trie", "/proc/net/fib_trie"),
    ] {
        field(k, js(&read(p)));
    }
    let mut blocks: Vec<String> =
        fs::read_dir("/sys/block").map(|d| d.flatten().map(|e| js(&e.file_name().to_string_lossy())).collect()).unwrap_or_default();
    blocks.sort();
    field("block_devices", format!("[{}]", blocks.join(",")));

    let mut fds = Vec::new();
    for fd in 0..3 {
        let link = fs::read_link(format!("/proc/self/fd/{fd}")).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        fds.push(js(&link));
    }
    field("stdio", format!("[{}]", fds.join(",")));

    let probes: Vec<String> = ["/", "/etc", "/host", "/tmp", "/dev", "/dev/shm", "/proc", "/sys"]
        .iter()
        .map(|d| format!("{}:{}", js(d), js(&write_probe(d))))
        .collect();
    field("write_probes", format!("{{{}}}", probes.join(",")));

    let mut files = Vec::new();
    walk("/", &mut files);
    files.sort();
    let files: Vec<String> = files.iter().map(|f| js(f)).collect();
    field("files", format!("[{}]", files.join(",")));

    let conf: Vec<String> = shared.config.iter().map(|(k, v)| format!("{}:{}", js(k), js(v))).collect();
    field("config_path", js(&shared.config_path));
    field("config", format!("{{{}}}", conf.join(",")));
    o.push('}');
    o
}

/// Which image this is: the id line of /etc/zeeflow-vm/release, so an update can be checked from outside.
fn image_id() -> String {
    read("/etc/zeeflow-vm/release").lines().find_map(|l| l.strip_prefix("id=")).unwrap_or("unknown").to_string()
}

fn knob(shared: &Shared, key: &str) -> bool {
    shared.config.get(key).is_some_and(|v| v == "true")
}

/// Method and path of an HTTP request whose header is complete.
fn request(text: &str) -> Option<(&str, &str)> {
    let mut words = text.lines().next()?.split(' ');
    Some((words.next()?, words.next()?))
}

fn answer(status: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// One control connection: one request, one answer. It also ends when the client closes, on an I/O error, or when the client has
/// sent nothing for the idle time (`control.idle_timeout_s`, 30 s) or does not take a reply for 5 s:
/// an abandoned connection gives its slot and its thread back.
fn client(mut stream: TcpStream, shared: Arc<Shared>) {
    let idle: u64 = shared.config.get("control.idle_timeout_s").and_then(|v| v.parse().ok()).filter(|v| *v > 0).unwrap_or(30);
    if stream.set_read_timeout(Some(Duration::from_secs(idle))).is_err()
        || stream.set_write_timeout(Some(Duration::from_secs(5))).is_err()
    {
        return;
    }
    let mut buf = [0u8; 4096];
    let mut pending = String::new();
    loop {
        let n = match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
        if pending.len() > 65536 {
            return;
        }
        if !pending.contains("\r\n\r\n") {
            continue;
        }
        let (mut status, mut exit) = ("200 OK", false);
        let body = match request(&pending) {
            Some(("GET", "/v1/info")) => format!(
                "{{\"name\":{},\"version\":{},\"image\":{}}}\n",
                js(read("/proc/sys/kernel/hostname").trim()),
                js(concat!("stand-in ", env!("CARGO_PKG_VERSION"))),
                js(&image_id())
            ),
            // The stand-in never plays.
            Some(("GET", "/v1/status")) => "{\"state\":\"stopped\"}\n".into(),
            Some(("GET", "/standin/report")) if knob(&shared, "standin.audit") => format!("{}\n", report(&shared)),
            Some(("POST", "/standin/exit")) if knob(&shared, "standin.audit") => {
                exit = true;
                "{}\n".into()
            }
            _ => {
                status = "404 Not Found";
                "{}\n".into()
            }
        };
        let _ = stream.write_all(answer(status, &body).as_bytes());
        let _ = stream.flush();
        if exit {
            std::process::exit(0);
        }
        return;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let config_path = match args.iter().position(|a| a == "--config").and_then(|i| args.get(i + 1)) {
        Some(p) => p.clone(),
        None => {
            eprintln!("usage: zeeflow-vm-standin --config <file>");
            std::process::exit(2);
        }
    };
    let config = parse_config(&read(&config_path));
    let debug = std::env::var("ZEEFLOW_VM_VARIANT").is_ok_and(|v| v == "debug");
    let start_uptime = read("/proc/uptime");

    let mlockall_errno = if unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) } == 0 { 0 } else { errno() };
    let listen = config.get("control.listen").cloned().unwrap_or_else(|| "0.0.0.0:18800".into());
    let shared = Arc::new(Shared {
        threads: Mutex::new(Vec::new()),
        clients: AtomicUsize::new(0),
        refused: AtomicU64::new(0),
        start_uptime,
        mlockall_errno,
        config,
        config_path,
    });

    let cpus = allowed_cpus();
    let Some(place) = placement(&shared.config, &cpus) else {
        if debug {
            eprintln!("[standin] the [threads] settings cannot be read");
        }
        std::process::exit(4);
    };
    // The main thread goes to its CPU first: the control threads it spawns later inherit that.
    let main_errno = pin(place.main);
    shared.threads.lock().unwrap().push(ThreadInfo { name: "main".into(), tid: gettid(), setup_errno: main_errno });

    let (ready_tx, ready_rx) = mpsc::channel();
    for cpu in &place.workers {
        let (s, r, cpu) = (shared.clone(), ready_tx.clone(), *cpu);
        std::thread::Builder::new().name(format!("dsp{cpu}")).spawn(move || worker(s, cpu, r)).expect("worker thread");
    }
    {
        let (s, r, cpu) = (shared.clone(), ready_tx.clone(), place.output);
        std::thread::Builder::new().name("output".into()).spawn(move || output(s, cpu, r)).expect("output thread");
    }
    for _ in 0..=place.workers.len() {
        let _ = ready_rx.recv();
    }

    let listener = match TcpListener::bind(&listen) {
        Ok(l) => l,
        Err(e) => {
            if debug {
                eprintln!("[standin] control listener {listen}: {e}");
            }
            std::process::exit(3);
        }
    };
    if debug {
        eprintln!(
            "[standin] up: control {listen}, {} dsp workers on cpus {:?}, output on cpu {}, the rest on cpu {}, config {}",
            place.workers.len(),
            place.workers,
            place.output,
            place.main,
            shared.config_path
        );
    }
    for stream in listener.incoming().flatten() {
        // The slot is taken here, before the thread exists, and given back when the client ends.
        if shared.clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
            shared.clients.fetch_sub(1, Ordering::SeqCst);
            shared.refused.fetch_add(1, Ordering::SeqCst);
            continue; // dropping the stream closes it
        }
        let s = shared.clone();
        let spawned = std::thread::Builder::new().name("control".into()).stack_size(CLIENT_STACK).spawn(move || {
            let slot = s.clone();
            client(stream, s);
            slot.clients.fetch_sub(1, Ordering::SeqCst);
        });
        if spawned.is_err() {
            shared.clients.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf(text: &str) -> Config {
        parse_config(text)
    }

    #[test]
    fn default_placement_is_output_last_workers_middle_rest_first() {
        let none = Config::new();
        assert_eq!(placement(&none, &[0, 1, 2, 3]), Some(Placement { main: 0, workers: vec![1, 2], output: 3 }));
        assert_eq!(placement(&none, &[0, 1, 2, 3, 4, 5, 6, 7]), Some(Placement { main: 0, workers: vec![1, 2, 3, 4, 5, 6], output: 7 }));
        assert_eq!(placement(&none, &[0, 1, 2]), Some(Placement { main: 0, workers: vec![1], output: 2 }));
        assert_eq!(placement(&none, &[0, 1]), Some(Placement { main: 0, workers: vec![0], output: 1 }));
        assert_eq!(placement(&none, &[0]), Some(Placement { main: 0, workers: vec![0], output: 0 }));
        assert_eq!(placement(&none, &[]), None);
    }

    #[test]
    fn placement_from_the_config() {
        let c = conf("[threads]\noutput_cpu = 2\nworker_cpus = \"0-1,3\"\nmain_cpu = 3\n");
        assert_eq!(placement(&c, &[0, 1, 2, 3]), Some(Placement { main: 3, workers: vec![0, 1, 3], output: 2 }));
        let words = conf("[threads]\noutput_cpu = \"last\"\nworker_cpus = \"middle\"\nmain_cpu = \"first\"\n");
        assert_eq!(placement(&words, &[0, 1, 2, 3]), placement(&Config::new(), &[0, 1, 2, 3]));
        for bad in ["output_cpu = \"x\"", "worker_cpus = \"1-\"", "worker_cpus = \"\"", "main_cpu = \"-1\""] {
            assert_eq!(placement(&conf(&format!("[threads]\n{bad}\n")), &[0, 1, 2, 3]), None, "{bad}");
        }
    }
}
