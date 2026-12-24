# A host on Windows

A Windows 11 PC can do the host's work: fetch the track, run the DSP, send the result to the [target](../target/README.md). More runs on it than on a small Linux image, and with a target that buffers, that costs no sample.

Our own host runs on Linux. **Nothing on this page has run on Windows.** Commands and settings come from Microsoft's documentation, linked
where they are used. The C++ and Rust pieces compile (C++ for Windows with a cross-compiler), and the Rust one was timed on Linux.

## Which grade?

| Grade | What you do | Take it when |
| --- | --- | --- |
| 1. Normal PC | run the host program, switch sleep off | the target holds 300 ms or more; start here; stop when the underrun counter stays at 0 |
| 2. Tuned PC | power plan, thread classes, cores set aside | the underrun counter is not 0, or the target's buffer must be small |
| 3. Linux VM in Hyper-V | the [clean Linux host](clean-vm.md) as a guest on the same PC | you want one host program for every system, and no port to Windows |
| For developing: WSL2 | build and try the Linux host in a window | while you write or change it. It shuts down when idle, so not for daily listening |

**How late may the host be?** Our target asks for 100 ms at a time and keeps 300 to 400 ms. An answer that is 100 ms late changes nothing you
can hear. For scale: on a busy Linux server (i9-12900K), a virtual machine's real-time thread *without* any priority on the server woke
at worst 7.3 ms late in about 460,000 wake-ups. Windows on a loaded PC may be worse, but it has to be forty times worse to matter here.
What does break playback is a stall of the whole PC: sleep, a restart for updates, a driver that blocks for half a second. After 2
seconds without an answer the target closes the stream ([protocol](../protocol/zeeflow-v1.md)).

If the target [preloads the finished track](../docs/concepts/ram-preload.md), even those stalls stop mattering once the track has arrived.

## Grade 1: a normal PC

`Status: written from documentation, not yet tried`

**1. Try the path before you write anything.** The [reference sender](../protocol/reference/) needs only Python; take 3.11 or newer, whose short waits are exact enough for pacing
(`winget install Python.Python.3.13`). It paces in the program itself, which is what Windows needs (see "Pacing"):

```powershell
py zeeflow_sender.py 192.168.1.50 --tone 1000 --rate 192000 --seconds 60 --pace 16000000
```

**2. Install the build tools** ([Microsoft's guide](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup)): the "Desktop
development with C++" workload of the Visual Studio Build Tools, then `winget install Rustlang.Rustup`. Build with
`cargo build --release`. Our own [host program](engine/README.md) does not build here as it is: its loader and its sender use Linux calls, so port them first
([below](#porting-the-linux-host)), or take grade 3 or WSL2. Add `-C target-feature=+crt-static` to `RUSTFLAGS` for a program without extra DLLs. If Smart App Control is on,
Windows may refuse to run what you built; the guide says so.

**3. Keep the PC awake while music plays.** The program calls `SetThreadExecutionState` (below). Without that, on mains power:
`powercfg /change standby-timeout-ac 0`. `powercfg /requests` shows which programs keep the PC awake now.

**4. Open the control port, and only that.** The host connects *out* to the target, so ZeeFlow needs no firewall rule. The player connects *in*:

```powershell
New-NetFirewallRule -DisplayName "ZeeFlow host control" -Direction Inbound -Action Allow -Protocol TCP `
  -LocalPort 18800 -RemoteAddress LocalSubnet -Profile Private -Program "C:\ZeeFlow\host.exe"
```

18800 is the port of our [control interface](../player/control-api.md). The rule applies on networks marked "Private" ([cmdlet](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule)).

**5. Start it with the PC.** A plain program is not a Windows service; a scheduled task is simplest. Two defaults work against you: a task gets
[priority 7, "below normal"](https://learn.microsoft.com/en-us/windows/win32/taskschd/tasksettings-priority), and it has a time limit. So set both:

```powershell
$a = New-ScheduledTaskAction -Execute "C:\ZeeFlow\host.exe" -Argument "--config C:\ZeeFlow\host.toml"
$t = New-ScheduledTaskTrigger -AtStartup
$s = New-ScheduledTaskSettingsSet -Priority 4 -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
$p = New-ScheduledTaskPrincipal -UserId "NT AUTHORITY\LOCAL SERVICE" -LogonType ServiceAccount
Register-ScheduledTask -TaskName "ZeeFlow host" -Action $a -Trigger $t -Settings $s -Principal $p
```

## Porting the Linux host

The DSP is plain arithmetic and moves as it is. What touches the system does not. We compiled our Linux sender for Windows to see what
breaks; the left column is that list plus what the engine around it uses.

| Linux | Windows |
| --- | --- |
| BSD sockets, `poll`, `close` | Winsock: `WSAStartup` first, `WSAPoll`, `closesocket`, `ioctlsocket(FIONBIO)`, errors from `WSAGetLastError` |
| `SO_MAX_PACING_RATE` | does not exist: see "Pacing" |
| `TCP_NODELAY`, keepalive 5 s / 1 s / 3 | the same names: [`TCP_KEEPIDLE`, `TCP_KEEPINTVL`, `TCP_KEEPCNT`](https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-tcp-socket-options), since Windows 10 1709 |
| 2 MiB send buffer (`SO_SNDBUFFORCE`) | `SO_SNDBUF`; set it before `connect` |
| `eventfd` to wake a waiting thread | `WSAEventSelect` and an event, or a loopback socket pair |
| `clock_gettime(CLOCK_MONOTONIC)` | [`QueryPerformanceCounter`](https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps) (Rust `Instant`, C++ `steady_clock`) |
| `clock_nanosleep` | a high-resolution waitable timer: "Timers" |
| `SCHED_FIFO` for the sending thread | [MMCSS](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service), task "Pro Audio" |
| `SCHED_BATCH` for the DSP threads | normal priority, power throttling switched off |
| `sched_setaffinity` | [CPU sets](https://learn.microsoft.com/en-us/windows/win32/procthread/cpu-sets), or `SetThreadAffinityMask` |
| `mlockall` | nothing for the whole program. [`VirtualLock`](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtuallock) per block, after raising the limit with `SetProcessWorkingSetSize` |
| huge pages | [`VirtualAlloc` with `MEM_LARGE_PAGES`](https://learn.microsoft.com/en-us/windows/win32/memory/large-page-support), once, at start; the account needs "Lock pages in memory" |

**Same samples as on Linux?** Only if you see to it. `sin`, `exp` and friends may differ in the last bit between C libraries, so ship
filter tables as files or carry your own functions. Do not use `/fp:fast`: it lets the compiler reorder and merge operations, which
[`/fp:precise`](https://learn.microsoft.com/en-us/cpp/build/reference/fp-specify-floating-point-behavior) in Visual Studio 2022 does not. Then compare a hash of
the output with the Linux build.

**Threads and sleep** (headers `windows.h` and `avrt.h`, link `avrt.lib`):

```cpp
// The thread that answers the target's requests: on time, short bursts of work.
bool make_sender_thread() {
    DWORD task = 0;
    HANDLE h = AvSetMmThreadCharacteristicsW(L"Pro Audio", &task);
    return h != nullptr && AvSetMmThreadPriority(h, AVRT_PRIORITY_HIGH);
}
// The DSP threads: normal priority, full clock speed, fast cores allowed.
bool make_worker_thread() {
    THREAD_POWER_THROTTLING_STATE s = {};
    s.Version = THREAD_POWER_THROTTLING_CURRENT_VERSION;
    s.ControlMask = THREAD_POWER_THROTTLING_EXECUTION_SPEED;
    s.StateMask = 0;                                   // 0 = do not throttle
    return SetThreadInformation(GetCurrentThread(), ThreadPowerThrottling, &s, sizeof s);
}
// While a stream plays. Undo with ES_CONTINUOUS alone, from the same thread.
void keep_awake() { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED); }
```

Do **not** put the DSP threads into MMCSS. It is made for threads that work briefly and wait; one that uses up its share is dropped to priority
1 to 7, below everything else.

### Timers

An ordinary `Sleep` is only as fine as the system tick, by default about 15 ms. Use
[`CreateWaitableTimerExW`](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-createwaitabletimerexw) with
`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` (Windows 10 1803 and later). Rust's `thread::sleep` and Python 3.11's `time.sleep` already do. This
replaces [`timeBeginPeriod(1)`](https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod), which since Windows 10 2004 no longer
changes the timer for other programs, and which Windows 11 may ignore for a minimised window.

### Pacing

ZeeFlow sends 100 ms of audio as one burst. *Pacing* stretches it, so that no switch queue or slow network adapter has to swallow it
at full speed. Linux does it per connection; Windows has no such socket option.

| Way | How | Judgement |
| --- | --- | --- |
| None | send the burst as it is | right when PC and target are both on 1 Gbit/s and the target has a gigabit network chip of its own, not behind USB 2.0 |
| **In your program** | send a step, sleep about 1 ms, send the next | **take this.** No rights needed, works everywhere |
| [qWAVE](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/api/qos2/nf-qos2-qossetflow) | `QOSAddSocketToFlow`, then `QOSSetFlow` with `QOSSetOutgoingRate` and `QOSShapeOnly` | Windows' packet scheduler does it; the rate is in bits and counts the headers |
| [QoS policy](https://learn.microsoft.com/en-us/powershell/module/netqos/new-netqospolicy) | `New-NetQosPolicy -Name "ZeeFlow" -IPProtocolMatchCondition TCP -IPDstPortMatchCondition 18900 -ThrottleRateActionBitsPerSecond 128000000` | for a program you cannot change; bits again |
| [`netsh int tcp set global pacingprofile=always`](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/netsh-interface) | for all TCP on the PC | you cannot give it a rate, so it does not replace the others |

In Rust, with nothing but the standard library:

```rust
/// Sends `data` no faster than `rate` bytes per second, in steps of about 1 ms.
fn send_paced(sock: &mut TcpStream, data: &[u8], rate: u64) -> std::io::Result<()> {
    let step = (rate / 1000).max(1460) as usize;
    let start = Instant::now();
    for (i, chunk) in data.chunks(step).enumerate() {
        let due = start + Duration::from_nanos((i * step) as u64 * 1_000_000_000 / rate);
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        sock.write_all(chunk)?;
    }
    Ok(())
}
```

Each step has its own due time counted from the start, so a late sleep does not add up. On Linux over loopback, 50 bursts of 614,400 bytes
(100 ms at 768 kHz) at 16 MB/s took 38.1 ms, 38.2 at worst; the ideal is 38.4.

**Which rate?** The burst must be through well within its 100 ms. 768 kHz needs 6.1 MB/s, so 16 MB/s is a good start. Go down to 8 MB/s, the
protocol's lowest, only for a target whose network chip hangs on USB 2.0, and then with a lower sample rate. At 100 MB/s a 1 ms step is
already 100 kB: a program cannot pace finely up there, and need not.

## Grade 2: a tuned PC

`Status: written from documentation, not yet tried`

Change one thing, measure, keep it or undo it. "Needed" means with a target that holds 300 ms.

| Setting | What it really changes | Needed? |
| --- | --- | --- |
| No sleep during play | removes the one stall that always breaks playback | **yes** |
| Restart times for updates ([active hours](https://learn.microsoft.com/en-us/windows/deployment/update/waas-restart)) | removes the second | **yes** |
| Cable instead of Wi-Fi | removes stalls of tens to hundreds of ms | **yes**, unless the target preloads |
| MMCSS for the sending thread | it runs before ordinary programs | optional; costs nothing |
| No throttling of the DSP threads | Windows may put background work on slow cores at low clock, mostly on battery | optional; costs nothing |
| Power plan "High performance" | steady clock, all cores awake; more heat, perhaps more fan | only if DSP time varies a lot |
| [Core parking off](https://learn.microsoft.com/en-us/windows-server/administration/performance-tuning/hardware/power/power-performance-tuning); idle states off (`IdleDisable`) | shorter wake-ups; with `IdleDisable` every core at full power all day | no |
| CPU sets for the host | keeps the host's threads on chosen cores; does **not** keep others off | useful when the PC also plays games |
| Reserved CPU sets | keeps ordinary threads off some cores | only for a dedicated PC |
| Network interrupts on core 0 (RSS) | interrupts leave the host's cores | no |
| Interrupt moderation | fewer interrupts per burst when **on** | leave it on |
| Real-time priority class | host runs before mouse, keyboard and disk flushing | **no**: a DSP loop can lock up the PC |
| Defender exclusion | fewer scans when files are opened | rarely: the track is in RAM. If at all, only the build folder |

```powershell
powercfg /setacvalueindex SCHEME_CURRENT SUB_PROCESSOR CPMINCORES 100       # core parking off. Note the old values first: powercfg /q
powercfg /setactive SCHEME_CURRENT
Set-NetAdapterRss -Name "Ethernet" -BaseProcessorNumber 0 -MaxProcessorNumber 2   # needs an adapter with RSS
```

**Setting cores aside.** `SetProcessDefaultCpuSets` and `SetThreadSelectedCpuSets` choose cores for your own threads. `GetSystemCpuSetInformation`
lists them; on mixed CPUs a higher `EfficiencyClass` is a faster core. Without code: `start "" /affinity F0 C:\ZeeFlow\host.exe` runs a
program on cores 4 to 7. To keep *others* away there are two ways:

- A system-wide reservation in the registry (`ReservedCpuSets`). Microsoft does not document it. [Process Lasso](https://bitsum.com/apps/process-lasso/docs/rules/reserved-cpu-sets/)
  sets it from a menu, and warns that it survives the program's removal. It needs a restart.
- **Windows IoT Enterprise** has the supported form, [soft real-time](https://learn.microsoft.com/en-us/windows/iot/iot-enterprise/soft-real-time/soft-real-time-device): the `SetRTCores` setting
  isolates the highest cores, interrupts stay on the others. Follow every step of that guide; it warns that the setting alone can leave the
  system unusable. It also switches Windows Update off, so you update by hand.

**Common advice** (a tray tool for the timer is a third: see "Timers"):

| Advice | What is behind it |
| --- | --- |
| `bcdedit /set useplatformclock yes` | forces the slower platform clock as the performance counter. Leave it alone |
| Switching off dozens of services | a sleeping service uses no processor. Measure which one runs before you blame it |

No published measurement we know of shows any of these at a DAC's output when a network target sits between ([what matters](../docs/concepts/what-matters.md)).

## Grade 3: a Linux VM in Hyper-V

`Status: written from documentation, not yet tried`

The [clean Linux VM](clean-vm.md) also runs on this PC. Hyper-V is in Windows 11 Pro, Enterprise and Education,
[not in Home](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/get-started/install-hyper-v).

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V -All      # then restart
New-VMSwitch -Name "LAN" -NetAdapterName "Ethernet" -AllowManagementOS $true   # the VM gets its own address on your network
New-VM -Name zeeflow-host -Generation 2 -MemoryStartupBytes 4GB -NewVHDPath C:\VM\zeeflow.vhdx -NewVHDSizeBytes 8GB -SwitchName "LAN"
Set-VMMemory zeeflow-host -DynamicMemoryEnabled $false
Set-VMProcessor zeeflow-host -Count 4
Set-VMFirmware zeeflow-host -EnableSecureBoot Off                              # for a kernel you built yourself
Set-VM zeeflow-host -AutomaticStartAction Start -AutomaticStopAction ShutDown -CheckpointType Disabled
```

- **Drivers:** a kernel made only for KVM finds no network card here. Build in the [Hyper-V drivers](https://docs.kernel.org/virt/hyperv/vmbus.html):
  VMBus, `netvsc`, and `storvsc` if it boots from the virtual disk. A generation 2 VM starts through UEFI, so give it a disk or ISO with a
  boot loader, not a bare kernel file (use `host.iso` or `host.vhdx`, a generation 2 VM and fixed memory: [pack it](ram-image.md#pack-it-as-a-disk-or-cd-image), [drivers](ram-image.md#drivers-for-hyper-v)).
- **No cores of its own.** On Windows 11 the Windows scheduler places the VM's processors, and the per-VM limits, weights and reserves
  [do not apply](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/manage/manage-hyper-v-scheduler-types). Isolation inside the guest does not stop Windows from
  pausing it. Treat it like grade 1: a buffer, not a promise.
- **Windows Server** can give a VM its own cores, which Windows 11 cannot: [`bcdedit /set hypervisorrootproc`](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/manage/manage-hyper-v-minroot-2016) keeps Windows on
  some cores, [CPU groups](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/manage/manage-hyper-v-cpugroups) bind the VM to others.

**WSL2** is also a Linux VM, with Microsoft's kernel, and [shuts down when idle](https://learn.microsoft.com/en-us/windows/wsl/wsl-config). It serves for building and testing: the Linux host should build unchanged, and since it connects out to the target it works through WSL's address
translation. For a player elsewhere to reach it, set `networkingMode=mirrored` in `.wslconfig` and open the
[Hyper-V firewall](https://learn.microsoft.com/en-us/windows/wsl/networking).

## Check that it worked

| Check | How | Pass |
| --- | --- | --- |
| **Gaps** | the target's underrun counter after an album or two, while you use the PC | 0. If so, stop tuning |
| Slowest answer | the target's request-to-answer time. Ours, Linux host, 705.6/768 kHz: 8 ms mean, 19 ms at worst | well under 300 ms |
| Drivers | [LatencyMon](https://www.resplendence.com/latencymon) for some minutes of play: longest ISR and DPC (a driver's urgent work), hard page faults | it names the driver to update |
| What ran instead | `wpr -start CPU -filemode`, play, `wpr -stop trace.etl`; open in Windows Performance Analyzer, ["DPC/ISR" and "CPU Usage (Precise)"](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/cpu-analysis) | your sending thread is never ready and waiting for long |

## What goes wrong

| You see | Look at |
| --- | --- |
| Stops after some minutes without mouse or keyboard | sleep: `powercfg /requests` must list the host |
| Fine by hand, gaps as a task | the task's priority 7 |
| Gaps only at the highest rate | DSP slower than real time, or the pace too low for the rate |
| Player cannot reach the host | the network is marked "Public", so the rule does not apply |

## Ask your LLM

- "Read `host/windows.md` and `protocol/zeeflow-v1.md`. Port `protocol/reference/zeeflow_sender.py` to Rust for Windows with the pacing function
  from this page, MMCSS for the sending thread, and a test against `zeeflow_receiver.py`."
- "Here is my LatencyMon report and the target's counters. Read the tables in `host/windows.md`. Is anything here worth changing at all?"
- "Read `host/clean-vm.md` and grade 3 of `host/windows.md`. Give me the commands for my PC one at a time and wait for my output after each."
