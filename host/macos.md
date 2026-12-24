# A host on macOS

A Mac with Apple silicon brings fast cores for the DSP and can stay awake all day on little power. Two things are out of your hands:
macOS decides which core a thread runs on, and there is no way to set a core aside. With a [target](../target/README.md) that buffers,
that does not matter.

Our own host runs on Linux. **Nothing on this page has run on a Mac.** It comes from Apple's documentation, headers and published kernel
source, linked where used. The C pieces compile for macOS on Apple silicon with a cross-compiler.

## Which way?

| Way | Take it when |
| --- | --- |
| 1. The host program natively | the target holds 300 ms or more. The normal case |
| 2. Natively, with care for threads and sleep | the Mac is used for other work at the same time |
| 3. A Linux VM on the Mac | you want the same host program as on Linux, or no port. Also good for developing |

**How late may the host be?** Our target asks for 100 ms at a time and keeps 300 to 400 ms, so an answer 100 ms late is not heard. Sleep is what
breaks playback: after 2 seconds without an answer the target closes the stream ([protocol](../protocol/zeeflow-v1.md)). If the target
[preloads the finished track](../docs/concepts/ram-preload.md), the Mac may even sleep once the track has arrived.

**Intel or Apple silicon?** Everything here applies to both, except: macOS 26 is the last version for Intel Macs, and some
interfaces below need macOS 27. Intel Macs have one kind of core and fans that a long filter will start.

## Way 1: a native program

`Status: written from documentation, not yet tried`

**1. Try the path first.** The [reference sender](../protocol/reference/) needs only Python, which comes with Apple's command line tools:

```sh
xcode-select --install
python3 zeeflow_sender.py 192.168.1.50 --tone 1000 --rate 192000 --seconds 60 --pace 16000000
```

**2. Build.** The same tools hold Apple's Clang for C and C++. Install Rust with [rustup](https://rustup.rs/), then `cargo build --release`. On an Apple
silicon Mac that gives a native ARM program. Our own [host program](engine/README.md) does not build here as it is: its loader and its sender use Linux calls, so port
them first ([table](#porting-table)), or take way 3. Code with x86 vector instructions (AVX) needs a NEON or plain version; do not run it through
Rosetta. For large FFTs, Apple's [Accelerate](https://developer.apple.com/documentation/accelerate) is tuned for these processors.

**3. Allow the local network.** Since macOS 15 a program needs the user's permission to reach devices at home
([Apple TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)). Who gets asked:

| How the host starts | Permission |
| --- | --- |
| from Terminal, or over SSH | allowed, no question |
| as a `launchd` **daemon** (system-wide), or as root | allowed, no question |
| as an app, or a `launchd` **agent** (per user) | a prompt the first time; later in System Settings > Privacy & Security > Local Network |

So a program that works in Terminal and fails as an agent is usually waiting for this answer. Sign it with a real certificate if you
ship it: macOS recognises programs by their signature.

**4. Firewall.** ZeeFlow connects *out*, so it needs nothing. The player connects *in* to the host's control port. If the
[firewall](https://support.apple.com/guide/mac-help/change-firewall-settings-on-mac-mh11783/mac) is on, add the program under
System Settings > Network > Firewall > Options.

**5. Start it with the Mac,** as a daemon: no login needed, no network prompt. `/Library/LaunchDaemons/org.example.zeeflow-host.plist`, owned by root:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>             <string>org.example.zeeflow-host</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/local/zeeflow/host</string>
    <string>--config</string> <string>/usr/local/zeeflow/host.toml</string>
  </array>
  <key>UserName</key>          <string>zeeflow</string>
  <key>RunAtLoad</key>         <true/>
  <key>KeepAlive</key>         <true/>
  <key>ProcessType</key>       <string>Interactive</string>
</dict>
</plist>
```

`UserName` is an ordinary account you made for it. **`ProcessType` matters**: without it launchd
[throttles the job's processor and disk use](https://keith.github.io/xcode-man-pages/launchd.plist.5.html); `Interactive` means no limits, as for an app.

```sh
sudo launchctl bootstrap system /Library/LaunchDaemons/org.example.zeeflow-host.plist
sudo launchctl kickstart -k system/org.example.zeeflow-host      # restart it
sudo launchctl bootout system/org.example.zeeflow-host           # stop and unload
```

## Way 2: threads, sleep and pacing

`Status: written from documentation, not yet tried`

### Porting table

We compiled our Linux sender for macOS to see what breaks. It is a short list:

| Linux | macOS |
| --- | --- |
| `SO_MAX_PACING_RATE` | **the same option, from macOS 27**: see "Pacing" |
| `TCP_KEEPIDLE` | named `TCP_KEEPALIVE`; `TCP_KEEPINTVL` and `TCP_KEEPCNT` are the same |
| `SOCK_NONBLOCK`, `SOCK_CLOEXEC` when making a socket | `fcntl` afterwards |
| `MSG_NOSIGNAL` | there too; or `SO_NOSIGPIPE` once per socket |
| `SO_SNDBUFFORCE` | plain `SO_SNDBUF`; the kernel's default ceiling is 8 MiB, so 2 MiB fits |
| `eventfd` | a pipe, or `kqueue` with `EVFILT_USER` |
| `clock_nanosleep` to a point in time | [`mach_wait_until`](https://developer.apple.com/library/archive/technotes/tn2169/_index.html) |
| `SCHED_FIFO` | the time-constraint policy, below |
| `sched_setaffinity`, `isolcpus` | nothing: "Cores" |
| `mlockall` | exists and [always fails](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_mman.c); use `mlock` per block, and enough RAM |

**Same samples as on Linux?** Clang [merges multiply and add](https://clang.llvm.org/docs/UsersManual.html) into one rounding where it can, and ARM always has that
instruction. Build with `-ffp-contract=off`, and ship filter tables as files, since `sin` and `exp` may differ in the last bit. Then compare a hash
of the output with the Linux build.

### Threads

| Thread | Give it | Why |
| --- | --- | --- |
| DSP workers | QoS class *user-initiated* | asks for speed; the system then prefers fast cores |
| Sender | time-constraint policy, the Mach form of real time | short work soon after waking |
| Everything else | QoS *utility* | [the system is more likely to use the slower cores](https://developer.apple.com/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon) |

QoS (quality of service) is a label for how urgent work is. Never label the DSP *background*. Do not mix it with `pthread_setschedparam`: that takes
the thread out of the QoS system for good.

```c
/* The thread that answers the target's requests: about 2 ms of work, done within 10 ms of waking. */
static bool make_sender_thread(void) {
    mach_timebase_info_data_t tb;
    mach_timebase_info(&tb);
    double ticks_per_ms = 1e6 * tb.denom / tb.numer;
    thread_time_constraint_policy_data_t p = {
        .period = 0,                                 /* no fixed rhythm: the target asks */
        .computation = (uint32_t)(2 * ticks_per_ms),
        .constraint = (uint32_t)(10 * ticks_per_ms),
        .preemptible = 1,
    };
    return thread_policy_set(pthread_mach_thread_np(pthread_self()), THREAD_TIME_CONSTRAINT_POLICY,
                             (thread_policy_t)&p, THREAD_TIME_CONSTRAINT_POLICY_COUNT) == KERN_SUCCESS;
}
/* The DSP threads. */
static bool make_worker_thread(void) { return pthread_set_qos_class_self_np(QOS_CLASS_USER_INITIATED, 0) == 0; }
```

The three numbers are a promise ([header](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/thread_policy.h)): how often, how much work, and by when. A thread that works longer than
it said may be interrupted. So the finished samples must be ready *before* the request comes; this thread only sends.

**Audio workgroups** tell the system that several real-time threads share one deadline
([Apple](https://developer.apple.com/documentation/audiotoolbox/understanding-audio-workgroups)). They help when the DAC hangs on this Mac and your threads run in step with
its audio callback: join the device's workgroup. A host that only sends over the network has no such callback and can do without. A
workgroup of your own (`AudioWorkIntervalCreate`) is possible; its use is where a measurement shows late threads.

### Cores

Apple silicon has fast cores (P) and economical ones (E). There is no call that pins a thread to one. The old "affinity tag" was only a
hint about shared cache, and on ARM the kernel [reports it as not supported](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/arm/cpu_affinity.h). Consequences for the DSP:

- Do not give each thread a fixed equal share: the one on a slow core finishes last. Cut the work into at least three times as many pieces as cores
  and let threads take the next free piece, as Apple advises, or use `dispatch_apply`.
- Do not wait in a loop; block on a semaphore. A spinning thread keeps a core from the one it is waiting for.
- Keep several blocks finished ahead, so that a slow block costs nothing.

### Sleep and App Nap

| Threat | Remedy |
| --- | --- |
| The Mac sleeps when idle | the program holds a power assertion while a stream plays: [`IOPMAssertionCreateWithName`](https://developer.apple.com/documentation/iokit/1557134-iopmassertioncreatewithname) with `kIOPMAssertPreventUserIdleSystemSleep`, or [`beginActivity`](https://developer.apple.com/documentation/foundation/processinfo/beginactivity(options:reason:)) in an app |
| Same, without code | `caffeinate -i ./host` ([manual](https://keith.github.io/xcode-man-pages/caffeinate.8.html)); on a Mac that is always a host, `sudo pmset -c sleep 0` |
| App Nap slows an app you do not look at | concerns apps with windows. The same assertion [prevents it](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/AppNap.html); a daemon is not affected |
| A closed laptop lid | sleeps in spite of `caffeinate -i`. Leave it open, or use a desktop Mac |
| Wi-Fi | AirDrop's radio link can take the adapter away for tens of ms about once a second. Use a cable, or a target with a deep buffer |

`pmset -g assertions` lists who keeps the Mac awake now.

### Pacing

Pacing stretches each 100 ms burst so that no switch or slow adapter has to take it at full speed. Why and how fast: [Windows page](windows.md#pacing).

| System | How |
| --- | --- |
| macOS 27 | `setsockopt(fd, SOL_SOCKET, SO_MAX_PACING_RATE, &rate, sizeof rate)` with a `uint64_t` in bytes per second, as on Linux. In Network.framework: [`nw_tcp_set_max_pacing_rate`](https://developer.apple.com/documentation/network/nw_tcp_set_max_pacing_rate(_:_:)) |
| macOS 26 and older | in the program: send a step, sleep about 1 ms, send the next. The Rust function on the Windows page is portable |

The socket form is described in an [Internet-Draft with an Apple author](https://datatracker.ietf.org/doc/html/draft-irtf-iccrg-pacing-05), and the option is in the current macOS headers.
If `setsockopt` fails, fall back to the second row; then one program serves all versions. The packet filter with `dnctl` can also limit a port, but it
is a tool for imitating bad networks: do not build on it.

## Way 3: a Linux VM

`Status: written from documentation, not yet tried`

Apple's [Virtualization framework](https://developer.apple.com/documentation/virtualization) runs Linux guests; two free programs make it easy. On Apple silicon the guest
is **ARM** Linux, so build the host and its kernel for `aarch64` ([kernel](../docs/kernel/build-arm.md)).

| | [UTM](https://docs.getutm.app/) | [Lima](https://lima-vm.io/docs/) |
| --- | --- | --- |
| Is | an app with windows | a command line tool |
| Take it for | running our [RAM image](ram-image.md#linux-guests-on-apple-silicon): choose "Use Apple Virtualization"; [Boot](https://docs.getutm.app/settings-apple/boot/) takes a kernel (**uncompressed**), a RAM disk and boot arguments | building and testing with an ordinary distribution |
| Network | "Shared" is enough to reach the target; "Bridged" gives the VM its own address, for a player on another computer | outgoing works at once; [`vzNAT`](https://lima-vm.io/docs/config/network/vznat/) lets the Mac reach the VM; bridged needs an extra helper |
| Cores | [default: as many as there are P-cores](https://docs.getutm.app/settings-apple/system/) | `--cpus` |

```sh
brew install lima
limactl start --name=zeeflow --cpus=4 --memory=4 --network=vzNAT template:ubuntu
limactl shell zeeflow
```

- Because ZeeFlow connects from host to target, address translation is no obstacle. Only the *player's* way in needs thought.
- The guest needs **virtio** drivers, as under KVM. The console is `hvc0`: `console=hvc0`.
- The guest's cores are threads of the Mac. `isolcpus` in the guest isolates nothing on the Mac, so count on the target's buffer, as in way 1.
- The Mac must stay awake for the VM too.

## Check that it worked

| Check | How | Pass |
| --- | --- | --- |
| **Gaps** | the target's underrun counter after an album or two of normal use | 0. If so, stop tuning |
| Slowest answer | the target's request-to-answer time. Ours, Linux host, 705.6/768 kHz: 8 ms mean, 19 ms at worst | well under 300 ms |
| Which cores work | `sudo powermetrics --samplers cpu_power -i 1000`, or Activity Monitor > Window > CPU History | DSP on the P-cores, with idle time left |
| Late threads | Instruments, template "System Trace" | the sender runs soon after it wakes |

## What goes wrong

| You see | Look at |
| --- | --- |
| Works in Terminal, "no route to host" as an app or agent | local network permission |
| Fine at first, gaps when the Mac is left alone | sleep, `ProcessType`, App Nap |
| DSP suddenly several times slower | wrong QoS class: the work moved to E-cores |
| Regular gaps on Wi-Fi only | AirDrop's radio; use a cable |
| Other samples than on Linux | `-ffp-contract`, maths functions |

## Ask your LLM

- "Read `host/macos.md` and `protocol/zeeflow-v1.md`. Write a ZeeFlow sender in Rust for macOS: kernel pacing if `setsockopt` accepts it, else in the program;
  a time-constraint thread for sending; a power assertion while a stream plays. Test it against `protocol/reference/zeeflow_receiver.py`."
- "My host works in Terminal but not as a launchd job. Use the tables in `host/macos.md` and tell me what to check, in order."
