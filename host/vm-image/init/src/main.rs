// SPDX-License-Identifier: MIT
//! PID 1 of the host VM: the first program the kernel starts, and the only one besides the host program.
//!
//! The whole system is this program, the host program and its config, all in the initramfs. It mounts /proc, /sys and /dev,
//! brings up the network card (static IPv4 from the kernel command line or image.conf), starts the host program as a user of
//! its own with exactly the rights it needs, and restarts it when it exits. A burst of exits reboots the VM.
//!
//! Production build: no console, no log line, no shell, root remounted read-only.
//! Debug build (`--features debug`): log lines on the console, a busybox shell on the serial console, a writable /tmp. The
//! shell code is not compiled into the production binary.

#![cfg_attr(not(feature = "debug"), allow(unused_variables))]

use std::ffi::CString;
use std::fs;
use std::time::{Duration, Instant};

const IMAGE_CONF: &str = "/etc/zeeflow-vm/image.conf";

/// Capabilities the program keeps: CAP_NET_ADMIN for the sender's socket buffer beyond the system's limit (SO_SNDBUFFORCE), CAP_SYS_NICE
/// for SCHED_FIFO on its stream thread (mlock needs none: RLIMIT_MEMLOCK is unlimited). Nothing else survives the exec.
const CAP_NET_ADMIN: u32 = 12;
const CAP_SYS_NICE: u32 = 23;
const PROGRAM_CAPS: [u32; 2] = [CAP_NET_ADMIN, CAP_SYS_NICE];

macro_rules! dlog {
    ($($a:tt)*) => {
        #[cfg(feature = "debug")]
        {
            // One write per line, so the kernel's own console lines cannot land inside it.
            use std::io::Write as _;
            let up = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
            let line = format!("[init {}] {}\n", up.split(' ').next().unwrap_or("?"), format!($($a)*));
            let _ = std::io::stderr().write_all(line.as_bytes());
        }
    };
}

struct Conf {
    hostname: String,
    ifname: String,
    ip: String,
    gw: String,
    program: String,
    program_args: Vec<String>,
    program_uid: u32,
    program_gid: u32,
    program_cpus: String,
    rt_throttle_off: bool,
    restart_burst: usize,
    restart_window: Duration,
}

impl Conf {
    fn defaults() -> Conf {
        Conf {
            hostname: "zeeflow-host".into(),
            ifname: String::new(),
            ip: String::new(),
            gw: String::new(),
            program: "/host/zeeflow-host".into(),
            program_args: vec!["--config".into(), "/etc/zeeflow/host.toml".into()],
            program_uid: 1000,
            program_gid: 1000,
            program_cpus: String::new(),
            rt_throttle_off: true,
            restart_burst: 5,
            restart_window: Duration::from_secs(60),
        }
    }

    /// image.conf: key=value lines.
    fn apply_image_conf(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "hostname" => self.hostname = v.into(),
                "if" => self.ifname = v.into(),
                "ip" => self.ip = v.into(),
                "gw" => self.gw = v.into(),
                "program" => self.program = v.into(),
                "program_args" => self.program_args = v.split_whitespace().map(String::from).collect(),
                "program_uid" => self.program_uid = v.parse().unwrap_or(self.program_uid),
                "program_gid" => self.program_gid = v.parse().unwrap_or(self.program_gid),
                "program_cpus" => self.program_cpus = v.into(),
                "rt_throttle" => self.rt_throttle_off = v == "off",
                "restart_burst" => self.restart_burst = v.parse().unwrap_or(self.restart_burst),
                "restart_window_s" => {
                    self.restart_window = Duration::from_secs(v.parse().unwrap_or(60));
                }
                _ => {}
            }
        }
    }

    /// The kernel command line's `zf.` words. A word that is there replaces the baked value,
    /// an empty one included (`zf.ip=` leaves no address, which the startup then refuses).
    fn apply_cmdline(&mut self, cmdline: &str) {
        // The VM's identity comes from the VM definition: only these four keys, nothing about the program.
        for word in cmdline.split_whitespace() {
            let Some(rest) = word.strip_prefix("zf.") else { continue };
            let Some((k, v)) = rest.split_once('=') else { continue };
            match k {
                "ip" => self.ip = v.into(),
                "gw" => self.gw = v.into(),
                "if" => self.ifname = v.into(),
                "hostname" => self.hostname = v.into(),
                _ => {}
            }
        }
    }
}

fn load_conf() -> Conf {
    let mut c = Conf::defaults();
    c.apply_image_conf(&fs::read_to_string(IMAGE_CONF).unwrap_or_default());
    c.apply_cmdline(&fs::read_to_string("/proc/cmdline").unwrap_or_default());
    c
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Startup cannot go on, so the program is not started: say why (debug), then reboot the VM. The
/// pause keeps a VM with a wrong setting from resetting many times a second; on the host it shows
/// as a VM that resets every few seconds and never answers.
fn startup_failure(why: &str) -> ! {
    dlog!("startup failure: {why}; the program is not started, rebooting");
    std::thread::sleep(Duration::from_secs(2));
    reboot(libc::RB_AUTOBOOT);
}

/// A mount the system needs: anything but success ends the startup.
fn must_mount(src: &str, target: &str, fstype: &str, flags: libc::c_ulong) {
    let (s, t, f) = (cstr(src), cstr(target), cstr(fstype));
    let r = unsafe { libc::mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), flags, std::ptr::null()) };
    if r != 0 {
        startup_failure(&format!("mount {target} ({fstype}): errno {}", errno()));
    }
}

/// fds 0-2 on `path` (the console in a debug build, /dev/null in production). All three or a
/// failed startup: the program must never inherit a descriptor the init did not choose.
fn stdio_to(path: &str) {
    let p = cstr(path);
    let ok = unsafe {
        let fd = libc::open(p.as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
        let ok = fd >= 0 && (0..3).all(|t| libc::dup2(fd, t) == t);
        if fd > 2 {
            libc::close(fd);
        }
        ok
    };
    if !ok {
        startup_failure(&format!("stdio on {path}"));
    }
}

// ---- network (ioctl; no netlink library, no DHCP, no resolver) ----------------------------------------

#[repr(C)]
struct IfReq {
    name: [u8; 16],
    data: [u8; 24],
}

#[repr(C)]
struct RtEntry {
    rt_pad1: libc::c_ulong,
    rt_dst: libc::sockaddr,
    rt_gateway: libc::sockaddr,
    rt_genmask: libc::sockaddr,
    rt_flags: libc::c_ushort,
    rt_pad2: libc::c_short,
    rt_pad3: libc::c_ulong,
    rt_pad4: *mut libc::c_void,
    rt_metric: libc::c_short,
    rt_dev: *mut libc::c_char,
    rt_mtu: libc::c_ulong,
    rt_window: libc::c_ulong,
    rt_irtt: libc::c_ushort,
}

const SIOCADDRT: libc::c_ulong = 0x890B;
const SIOCGIFFLAGS: libc::c_ulong = 0x8913;
const SIOCSIFFLAGS: libc::c_ulong = 0x8914;
const SIOCSIFADDR: libc::c_ulong = 0x8916;
const SIOCSIFNETMASK: libc::c_ulong = 0x891C;

fn ifreq(name: &str) -> IfReq {
    let mut r = IfReq { name: [0; 16], data: [0; 24] };
    let b = name.as_bytes();
    let n = b.len().min(15);
    r.name[..n].copy_from_slice(&b[..n]);
    r
}

/// A sockaddr_in for `addr`, as the 16 bytes the ioctls take.
fn sockaddr_in(addr: [u8; 4]) -> [u8; 16] {
    let mut s = [0u8; 16];
    s[..2].copy_from_slice(&(libc::AF_INET as u16).to_ne_bytes());
    s[4..8].copy_from_slice(&addr);
    s
}

fn parse_v4(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut n = 0;
    for part in s.split('.') {
        if n == 4 {
            return None;
        }
        out[n] = part.parse().ok()?;
        n += 1;
    }
    (n == 4).then_some(out)
}

fn if_up(sock: i32, name: &str) -> bool {
    let mut r = ifreq(name);
    unsafe {
        if libc::ioctl(sock, SIOCGIFFLAGS as _, &mut r) != 0 {
            return false;
        }
        let mut flags = i16::from_ne_bytes([r.data[0], r.data[1]]);
        flags |= (libc::IFF_UP | libc::IFF_RUNNING) as i16;
        r.data[..2].copy_from_slice(&flags.to_ne_bytes());
        libc::ioctl(sock, SIOCSIFFLAGS as _, &r) == 0
    }
}

fn sysctl(path: &str, value: &str) -> bool {
    fs::write(path, value).is_ok()
}

/// A kernel setting that must take if the kernel has it (a kernel built without the feature has no file).
fn sysctl_if_present(path: &str, value: &str) {
    if std::path::Path::new(path).exists() && !sysctl(path, value) {
        startup_failure(&format!("write {path}"));
    }
}

/// The IPv4 part of the network setup, from `ip` and `gw` of image.conf and the command line.
#[derive(Debug, PartialEq)]
struct NetPlan {
    addr: ([u8; 4], u32),
    gw: Option<[u8; 4]>,
}

/// The address is required: the control port, what the player talks to, is an IPv4
/// listener, so a VM without an IPv4 address would be up and unreachable. No address at all, an
/// empty `zf.ip=` and an address that cannot be read are the same startup failure. The
/// gateway may be left out (the LAN only); one that is there must be an address.
fn net_plan(ip: &str, gw: &str) -> Result<NetPlan, String> {
    if ip.is_empty() {
        return Err("no IPv4 address: set zf.ip=A.B.C.D/N on the kernel command line (or ip= in image.conf)".into());
    }
    let parsed = ip.split_once('/').and_then(|(a, p)| Some((parse_v4(a)?, p.parse::<u32>().ok()?)));
    let addr = match parsed {
        Some((a, p)) if (1..=32).contains(&p) => (a, p),
        _ => return Err(format!("ip '{ip}' is not A.B.C.D/N with N from 1 to 32")),
    };
    let gw = if gw.is_empty() {
        None
    } else {
        match parse_v4(gw) {
            Some(g) => Some(g),
            None => return Err(format!("gw '{gw}' is not A.B.C.D")),
        }
    };
    Ok(NetPlan { addr, gw })
}

/// The NIC: the configured name, else the first interface that is not the loopback. The driver is
/// built in, so it is there when init starts; the short poll covers a slow probe.
fn find_nic(want: &str) -> Option<String> {
    for _ in 0..100 {
        let mut names: Vec<String> = fs::read_dir("/sys/class/net")
            .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        names.sort();
        let hit = if want.is_empty() {
            names.into_iter().find(|n| n != "lo")
        } else {
            names.into_iter().find(|n| n == want)
        };
        if hit.is_some() {
            return hit;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

/// One attempt at the whole network setup. Every step is required: an error means the program
/// would start with a network that is not the configured one.
fn network(c: &Conf, plan: &NetPlan) -> Result<(), String> {
    let sock = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if sock < 0 {
        return Err(format!("AF_INET socket: errno {}", errno()));
    }
    let result = network_on(sock, c, plan);
    unsafe { libc::close(sock) };
    result
}

fn network_on(sock: i32, c: &Conf, plan: &NetPlan) -> Result<(), String> {
    if !if_up(sock, "lo") {
        return Err(format!("lo up: errno {}", errno()));
    }
    let Some(nic) = find_nic(&c.ifname) else {
        return Err(if c.ifname.is_empty() { "no network interface".into() } else { format!("no interface '{}'", c.ifname) });
    };
    // IPv4 only: a kernel that has IPv6 gives the NIC no address of it.
    sysctl_if_present("/proc/sys/net/ipv6/conf/all/disable_ipv6", "1");
    // A lost last packet of an answer is sent again after this floor; the kernel's own 200 ms uses up most of a target's
    // queue (docs/research/protocols/buffering.md). Read when a socket is made: set before the host program starts.
    sysctl_if_present("/proc/sys/net/ipv4/tcp_rto_min_us", "40000");
    let (a, p) = plan.addr;
    let mask = u32::MAX << (32 - p);
    let mut r = ifreq(&nic);
    r.data[..16].copy_from_slice(&sockaddr_in(a));
    if unsafe { libc::ioctl(sock, SIOCSIFADDR as _, &r) } != 0 {
        return Err(format!("{nic}: set address {}: errno {}", c.ip, errno()));
    }
    r.data[..16].copy_from_slice(&sockaddr_in(mask.to_be_bytes()));
    if unsafe { libc::ioctl(sock, SIOCSIFNETMASK as _, &r) } != 0 {
        return Err(format!("{nic}: set netmask /{p}: errno {}", errno()));
    }
    dlog!("network: {nic} {}", c.ip);
    if !if_up(sock, &nic) {
        return Err(format!("{nic} up: errno {}", errno()));
    }
    dlog!("network: {nic} up");

    if let Some(g) = plan.gw {
        let mut rt: RtEntry = unsafe { std::mem::zeroed() };
        unsafe {
            std::ptr::copy_nonoverlapping(sockaddr_in([0; 4]).as_ptr(), &raw mut rt.rt_dst as *mut u8, 16);
            std::ptr::copy_nonoverlapping(sockaddr_in([0; 4]).as_ptr(), &raw mut rt.rt_genmask as *mut u8, 16);
            std::ptr::copy_nonoverlapping(sockaddr_in(g).as_ptr(), &raw mut rt.rt_gateway as *mut u8, 16);
        }
        rt.rt_flags = (libc::RTF_UP | libc::RTF_GATEWAY) as libc::c_ushort;
        // EEXIST: the route is there from an earlier attempt.
        if unsafe { libc::ioctl(sock, SIOCADDRT as _, &rt) } != 0 && errno() != libc::EEXIST {
            return Err(format!("default route via {}: errno {}", c.gw, errno()));
        }
        dlog!("network: default route via {}", c.gw);
    }
    Ok(())
}

// ---- the host program ---------------------------------------------------------------------------------

#[repr(C)]
struct CapHeader {
    version: u32,
    pid: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CapData {
    effective: u32,
    permitted: u32,
    inheritable: u32,
}

const LINUX_CAPABILITY_VERSION_3: u32 = 0x2008_0522;

fn parse_cpus(list: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for part in list.split(',').filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) {
                    out.extend(a..=b);
                }
            }
            None => {
                if let Ok(a) = part.parse() {
                    out.push(a);
                }
            }
        }
    }
    out
}

/// Runs in the forked child. Any failed step ends the child: the program never runs with the wrong
/// identity or more privilege than `PROGRAM_CAPS`.
unsafe fn exec_program(c: &Conf, sigs: &libc::sigset_t) -> ! {
    unsafe {
        libc::sigprocmask(libc::SIG_UNBLOCK, sigs, std::ptr::null_mut());
        libc::setsid();

        // What real-time audio needs from the system side; the program pins and prioritises its own threads.
        let rt = libc::rlimit { rlim_cur: 99, rlim_max: 99 };
        let inf = libc::rlimit { rlim_cur: libc::RLIM_INFINITY, rlim_max: libc::RLIM_INFINITY };
        let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        if libc::setrlimit(libc::RLIMIT_RTPRIO, &rt) != 0
            || libc::setrlimit(libc::RLIMIT_MEMLOCK, &inf) != 0
            || libc::setrlimit(libc::RLIMIT_CORE, &none) != 0
        {
            libc::_exit(126);
        }
        let cpus = parse_cpus(&c.program_cpus);
        if !cpus.is_empty() {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            for cpu in cpus {
                libc::CPU_SET(cpu, &mut set);
            }
            if libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set) != 0 {
                libc::_exit(126);
            }
        }

        let last: u32 = fs::read_to_string("/proc/sys/kernel/cap_last_cap")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(40);
        for cap in 0..=last {
            if !PROGRAM_CAPS.contains(&cap) && libc::prctl(libc::PR_CAPBSET_DROP, cap as libc::c_ulong, 0, 0, 0) != 0 {
                libc::_exit(126);
            }
        }
        if libc::prctl(libc::PR_SET_KEEPCAPS, 1, 0, 0, 0) != 0
            || libc::setgroups(0, std::ptr::null()) != 0
            || libc::setresgid(c.program_gid, c.program_gid, c.program_gid) != 0
            || libc::setresuid(c.program_uid, c.program_uid, c.program_uid) != 0
        {
            libc::_exit(126);
        }
        let mask = PROGRAM_CAPS.iter().fold(0u32, |m, cap| m | (1 << cap));
        let header = CapHeader { version: LINUX_CAPABILITY_VERSION_3, pid: 0 };
        let data = [
            CapData { effective: mask, permitted: mask, inheritable: mask },
            CapData { effective: 0, permitted: 0, inheritable: 0 },
        ];
        if libc::syscall(libc::SYS_capset, &header, data.as_ptr()) != 0 {
            libc::_exit(126);
        }
        for cap in PROGRAM_CAPS {
            if libc::prctl(libc::PR_CAP_AMBIENT, libc::PR_CAP_AMBIENT_RAISE, cap as libc::c_ulong, 0, 0) != 0 {
                libc::_exit(126);
            }
        }
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            libc::_exit(126);
        }

        let prog = cstr(&c.program);
        let mut argv_owned = vec![prog.clone()];
        argv_owned.extend(c.program_args.iter().map(|a| cstr(a)));
        let mut argv: Vec<*const libc::c_char> = argv_owned.iter().map(|a| a.as_ptr()).collect();
        argv.push(std::ptr::null());
        let variant = if cfg!(feature = "debug") { c"ZEEFLOW_VM_VARIANT=debug" } else { c"ZEEFLOW_VM_VARIANT=production" };
        let envp = [variant.as_ptr(), std::ptr::null()];
        libc::execve(prog.as_ptr(), argv.as_ptr(), envp.as_ptr());
        libc::_exit(127);
    }
}

/// fork(), tried again a few times when it fails. `Some(0)` in the child, `Some(pid > 0)` in the
/// parent, `None` when every attempt failed: never the -1 that kill() and waitpid() read as
/// "every process".
fn fork_retry(mut fork: impl FnMut() -> libc::pid_t, attempts: u32, pause: Duration) -> Option<libc::pid_t> {
    for attempt in 0..attempts {
        let pid = fork();
        if pid >= 0 {
            return Some(pid);
        }
        if attempt + 1 < attempts {
            std::thread::sleep(pause);
        }
    }
    None
}

/// Starts the program and returns its pid, always positive. If no process can be made the VM reboots.
fn spawn_program(c: &Conf, sigs: &libc::sigset_t) -> libc::pid_t {
    match fork_retry(|| unsafe { libc::fork() }, 5, Duration::from_millis(200)) {
        Some(0) => unsafe { exec_program(c, sigs) },
        Some(pid) => {
            dlog!("program: started pid {pid} ({} {})", c.program, c.program_args.join(" "));
            pid
        }
        None => startup_failure("fork for the program failed five times"),
    }
}

/// Debug only: a shell on the console's own tty (the serial port under `console=ttyS0`).
#[cfg(feature = "debug")]
fn spawn_shell(sigs: &libc::sigset_t) -> Option<libc::pid_t> {
    let active = fs::read_to_string("/sys/class/tty/console/active").unwrap_or_default();
    let tty = format!("/dev/{}", active.split_whitespace().last().unwrap_or("ttyS0"));
    let pid = fork_retry(|| unsafe { libc::fork() }, 2, Duration::from_millis(200))?;
    if pid == 0 {
        unsafe {
            libc::sigprocmask(libc::SIG_UNBLOCK, sigs, std::ptr::null_mut());
            libc::setsid();
            let p = cstr(&tty);
            let fd = libc::open(p.as_ptr(), libc::O_RDWR);
            if fd < 0 {
                libc::_exit(125);
            }
            libc::ioctl(fd, libc::TIOCSCTTY as _, 0);
            for t in 0..3 {
                libc::dup2(fd, t);
            }
            if fd > 2 {
                libc::close(fd);
            }
            let argv = [c"sh".as_ptr(), std::ptr::null()];
            let envp = [
                c"PATH=/bin".as_ptr(),
                c"HOME=/tmp".as_ptr(),
                c"TERM=vt100".as_ptr(),
                c"PS1=zeeflow-vm(debug)# ".as_ptr(),
                std::ptr::null(),
            ];
            libc::execve(c"/bin/busybox".as_ptr(), argv.as_ptr(), envp.as_ptr());
            libc::_exit(127);
        }
    }
    dlog!("debug shell: pid {pid} on {tty}");
    Some(pid)
}

fn reboot(how: libc::c_int) -> ! {
    dlog!("reboot({how:#x})");
    unsafe {
        libc::sync();
        libc::reboot(how);
    }
    // Only reached if the call was refused: let the kernel panic (panic=-1 reboots).
    std::process::exit(1);
}

fn main() {
    if unsafe { libc::getpid() } != 1 {
        eprintln!("zeeflow-vm init: runs only as PID 1 of the host VM");
        std::process::exit(2);
    }
    // Every step below is required. One that fails ends in startup_failure(): the program is never
    // started on a half-made system.
    let nosuid_noexec = libc::MS_NOSUID | libc::MS_NOEXEC;
    must_mount("proc", "/proc", "proc", nosuid_noexec | libc::MS_NODEV);
    must_mount("sysfs", "/sys", "sysfs", nosuid_noexec | libc::MS_NODEV | libc::MS_RDONLY);
    must_mount("devtmpfs", "/dev", "devtmpfs", nosuid_noexec);

    #[cfg(feature = "debug")]
    {
        stdio_to("/dev/console");
        must_mount("tmpfs", "/tmp", "tmpfs", libc::MS_NOSUID | libc::MS_NODEV);
    }
    #[cfg(not(feature = "debug"))]
    {
        // The production image is silent. No console is opened and the kernel's own
        // messages stop reaching any console (a kernel built without printk has no such setting).
        stdio_to("/dev/null");
        sysctl_if_present("/proc/sys/kernel/printk", "0 0 0 0");
    }
    dlog!("host VM init, debug variant");

    let conf = load_conf();
    let host = cstr(&conf.hostname);
    unsafe { libc::sethostname(host.as_ptr(), conf.hostname.len()) };
    if conf.rt_throttle_off {
        // The sender's stream thread is SCHED_FIFO and sleeps between its jobs: the default 95 % real-time budget could stall it for
        // 50 ms in a second, and is not needed as long as that thread sleeps.
        sysctl_if_present("/proc/sys/kernel/sched_rt_runtime_us", "-1");
        dlog!("sched_rt_runtime_us=-1");
    }

    // A setting that cannot be read is not retried. A step that failed is tried three times (the
    // NIC is also waited for, 5 s each time), then the VM reboots.
    let plan = match net_plan(&conf.ip, &conf.gw) {
        Ok(plan) => plan,
        Err(why) => startup_failure(&format!("network settings: {why}")),
    };
    let mut attempt = 1;
    while let Err(why) = network(&conf, &plan) {
        dlog!("network: attempt {attempt} of 3 failed: {why}");
        if attempt == 3 {
            startup_failure(&format!("network: {why}"));
        }
        attempt += 1;
        std::thread::sleep(Duration::from_secs(1));
    }

    #[cfg(not(feature = "debug"))]
    {
        // Nothing in the VM is writable from here on: there is no disk, and the RAM root is read-only.
        must_mount("", "/", "", libc::MS_REMOUNT | libc::MS_RDONLY);
    }

    let mut sigs: libc::sigset_t = unsafe { std::mem::zeroed() };
    unsafe {
        libc::sigemptyset(&mut sigs);
        for s in [libc::SIGCHLD, libc::SIGTERM, libc::SIGINT] {
            libc::sigaddset(&mut sigs, s);
        }
        libc::sigprocmask(libc::SIG_BLOCK, &sigs, std::ptr::null_mut());
        // Ctrl-Alt-Del arrives as SIGINT instead of an instant reset.
        libc::reboot(libc::RB_DISABLE_CAD);
    }

    #[cfg(feature = "debug")]
    let mut shell = spawn_shell(&sigs);
    let mut program = spawn_program(&conf, &sigs);
    let mut exits: Vec<Instant> = Vec::new();

    loop {
        let sig = unsafe { libc::sigwaitinfo(&sigs, std::ptr::null_mut()) };
        if sig == libc::SIGTERM || sig == libc::SIGINT {
            // Asked to stop: the program gets SIGTERM (it ends its stream and exits), then the VM
            // powers off (SIGTERM) or reboots (SIGINT). Nothing is saved: there is nothing to save.
            // `program` is a real pid by construction (spawn_program); the test keeps it that way.
            let deadline = Instant::now() + Duration::from_secs(3);
            if program > 0 {
                unsafe { libc::kill(program, libc::SIGTERM) };
            }
            while program > 0 && Instant::now() < deadline {
                let r = unsafe { libc::waitpid(program, std::ptr::null_mut(), libc::WNOHANG) };
                if r != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            reboot(if sig == libc::SIGTERM { libc::RB_POWER_OFF } else { libc::RB_AUTOBOOT });
        }
        loop {
            let mut status = 0;
            let pid = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
            if pid <= 0 {
                break;
            }
            #[cfg(feature = "debug")]
            if Some(pid) == shell {
                shell = spawn_shell(&sigs);
                continue;
            }
            if pid != program {
                continue;
            }
            // Policy: any exit of the program, clean or not, is answered by a restart in place.
            // `restart_burst` exits inside `restart_window_s` reboot the VM instead.
            dlog!("program: pid {pid} ended, wait status {status:#x}");
            let now = Instant::now();
            exits.retain(|t| now.duration_since(*t) < conf.restart_window);
            exits.push(now);
            if exits.len() >= conf.restart_burst {
                dlog!("program: {} exits inside {:?}: rebooting the VM", exits.len(), conf.restart_window);
                reboot(libc::RB_AUTOBOOT);
            }
            std::thread::sleep(Duration::from_millis(100 * exits.len() as u64));
            program = spawn_program(&conf, &sigs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_plan_requires_a_usable_address() {
        assert_eq!(net_plan("10.0.2.15/24", ""), Ok(NetPlan { addr: ([10, 0, 2, 15], 24), gw: None }));
        assert_eq!(net_plan("10.0.2.15/24", "10.0.2.2"), Ok(NetPlan { addr: ([10, 0, 2, 15], 24), gw: Some([10, 0, 2, 2]) }));
        // No address (omitted, or an explicit empty zf.ip=) is as wrong as an unreadable one.
        for bad in ["", "10.0.2.15/33", "10.0.2.15/0", "10.0.2.15", "10.0.2/24", "10.0.2.256/24", "10.0.2.15/x", "a.b.c.d/24", "/24"] {
            assert!(net_plan(bad, "").is_err(), "ip '{bad}'");
            assert!(net_plan(bad, "10.0.2.2").is_err(), "ip '{bad}' with a gateway");
        }
        for bad in ["10.0.2", "gateway", "10.0.2.2/24", "300.1.1.1"] {
            assert!(net_plan("10.0.2.15/24", bad).is_err(), "gw '{bad}'");
        }
    }

    #[test]
    fn an_empty_override_on_the_command_line_clears_a_baked_address() {
        let mut c = Conf::defaults();
        c.apply_image_conf("ip=192.168.1.50/24\ngw=192.168.1.1\n");
        c.apply_cmdline("console=ttynull zf.ip= quiet");
        assert_eq!(c.ip, "");
        assert!(net_plan(&c.ip, &c.gw).is_err());
        c.apply_cmdline("zf.ip=10.0.2.15/24 zf.gw=10.0.2.2 zf.other=x");
        assert_eq!((c.ip.as_str(), c.gw.as_str()), ("10.0.2.15/24", "10.0.2.2"));
    }

    #[test]
    fn fork_retry_never_returns_a_failed_pid() {
        let mut calls = 0;
        let failed = fork_retry(
            || {
                calls += 1;
                -1
            },
            5,
            Duration::ZERO,
        );
        assert_eq!((failed, calls), (None, 5));
        let mut answers = [-1, -1, 77].into_iter();
        assert_eq!(fork_retry(|| answers.next().unwrap(), 5, Duration::ZERO), Some(77));
        assert_eq!(fork_retry(|| 0, 5, Duration::ZERO), Some(0));
    }

    #[test]
    fn cpu_lists() {
        assert_eq!(parse_cpus("0-2,5"), vec![0, 1, 2, 5]);
        assert!(parse_cpus("").is_empty());
    }
}
