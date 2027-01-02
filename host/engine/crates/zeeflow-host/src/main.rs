// SPDX-License-Identifier: MIT
//! The host program: `zeeflow-host --config host.toml`. With `--bench` it prints what each DSP part costs on this computer.
//! With `--room <folder>` it makes a room correction from measurements, with `--room-sweep <file>` the test file for them; then it
//! ends (`docs/dsp/room.md`).
//!
//! One process: the control server (`player/control-api.md`), the player core behind it, and the sender's stream to the
//! target. It writes two small files, the DSP choices made
//! from the player and what the DSP parts cost here, and needs no other program. In the clean VM it is the only program; on an ordinary PC it runs as
//! an ordinary user.
//!
//! It says on stderr that it runs, or why it ended. Exit codes: 2 the command line or the file, 3 the config, 4 the threads'
//! processors or priority, 5 locking the memory, 6 the sender, 7 the engine, 8 the control server,
//! 9 a room correction that could not be made.
//!
//! **To add a DSP part**, see `parts` in `lib.rs`.

use engine_control::engine::Engine;
use engine_control::server::{self, Listen, Server};
use engine_core::{Config, CoreEngine};
use engine_sender::{LINKED_FAKE, Sender};
use std::sync::{Arc, Mutex};
use zeeflow_host::config::Settings;
use zeeflow_host::{add_tone, make_room, measure, parts, place, set_dsd_step, write_sweep};

fn die(code: i32, why: impl std::fmt::Display) -> ! {
    eprintln!("zeeflow-host: {why}");
    std::process::exit(code)
}

/// SIGTERM and SIGINT are taken by the main thread's `sigwait`. Blocked here, before any other thread exists, they are blocked
/// in all of them.
fn block_stop_signals() -> libc::sigset_t {
    // SAFETY: `set` is initialised by sigemptyset before use.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--bench"] {
        return measure::table(&parts());
    }
    let path = match &args[..] {
        [flag, path] if flag == "--config" => path,
        [flag, folder, settings @ ..] if flag == "--room" => return println!("{}", make_room(folder, settings).unwrap_or_else(|e| die(9, e))),
        [flag, file, rate @ ..] if flag == "--room-sweep" && rate.len() < 2 => return println!("{}", write_sweep(file, rate.first()).unwrap_or_else(|e| die(9, e))),
        _ => die(2, "usage: zeeflow-host --config <host.toml>, or zeeflow-host --bench, or zeeflow-host --room <folder> [low=45 ...], or zeeflow-host --room-sweep <file> [rate]"),
    };
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| die(2, format!("{path}: {e}")));
    let s = Settings::parse(&text).unwrap_or_else(|e| die(3, format!("{path}: {e}")));

    let place = place::placement(&s, &place::allowed_cpus()).unwrap_or_else(|e| die(4, e));
    let stop = block_stop_signals();
    if let Some(cpu) = place.main {
        // Every thread made from here on inherits this place.
        place::pin(0, cpu).unwrap_or_else(|e| die(4, format!("pinning the main thread to processor {cpu}: errno {e}")));
    }
    // SAFETY: no pointers.
    if s.lock_memory && unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) } != 0 {
        die(5, format!("threads.lock_memory: {} (it needs the right CAP_IPC_LOCK, or a higher `ulimit -l`)", std::io::Error::last_os_error()));
    }

    if s.realtime && !place::may_run_realtime() {
        die(4, "threads.realtime: this program may not use real-time priority; it needs the right CAP_SYS_NICE, or `ulimit -r 99`");
    }

    let allow: Vec<&str> = s.allow.iter().map(String::as_str).collect();
    let mut loader = engine_loader::Config::new(&allow).unwrap_or_else(|e| die(3, format!("{path}: source.allow: {e:?}")));
    if let Some(mib) = s.ram_mib {
        loader.ram_budget_bytes = mib << 20;
        // The budget is the limit: no smaller cap of its own on a long track's samples.
        loader.max_pcm_bytes = loader.ram_budget_bytes;
    }
    let mut registry = parts();
    if let Some(way) = s.dsd_step {
        set_dsd_step(&mut registry, way);
    }
    let measured = registry.clone();
    if let Some((bits, steps)) = s.ladder {
        dsp_ladder_steady::register_measured(&mut registry, bits, steps).unwrap_or_else(|e| die(3, format!("{path}: ladder.measured: {e}")));
    }
    let folder = std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(""));
    for line in add_tone(&mut registry, &s.tone, folder).unwrap_or_else(|e| die(3, format!("{path}: {e}"))) {
        eprintln!("zeeflow-host: {line}");
    }
    let sender = Sender::new().unwrap_or_else(|e| die(6, format!("the sender: {e}")));
    let config = Config {
        outputs: s.outputs.iter().map(|o| o.engine.clone()).collect(),
        registry,
        loader,
        realtime: s.realtime,
        output_cpu: place.output.map(|c| c as u32),
        event_cpu: place.main.map(|c| c as u32),
        two_threads: place.dsp.len() != 1,
        buffer_ms: s.buffer_ms,
    };
    let mut engine = CoreEngine::new(config, sender).unwrap_or_else(|e| die(7, e));
    engine.set_spare(place::be_nice);
    for (i, o) in s.outputs.iter().enumerate() {
        let output = engine_control::engine::Output(i as u8);
        engine.set_changes(output, o.changes);
        engine.set_soft_edges(output, o.soft_edges);
    }
    place::place_dsp(&place.dsp).unwrap_or_else(|e| die(4, e));

    let outputs = s
        .outputs
        .iter()
        .map(|o| engine_control::host::OutputConfig {
            id: o.id,
            name: o.name.clone(),
            limits: o.engine.limits,
            max_step_up_db: o.max_step_up_db,
            max_rate_hz: Some(o.engine.max_rate_hz),
        })
        .collect();
    let mut control = server::Config::new(&s.name, outputs);
    control.listen = s.listen.iter().map(|a| Listen { addr: *a, output: None }).collect();
    control.listen.extend(s.outputs.iter().enumerate().filter_map(|(i, o)| Some(Listen { addr: o.listen?, output: Some(engine_control::engine::Output(i as u8)) })));
    control.start = s.start;
    control.token = s.token;
    control.host_names = s.host_names;
    // Where it cannot be written, as in the VM, a choice lasts until the next start.
    let state_file: std::path::PathBuf = s.state_file.map_or_else(|| std::path::Path::new(path).with_extension("state.json"), Into::into);
    let speeds_file = state_file.with_extension("speeds");
    control.state_file = Some(state_file);
    let engine = Arc::new(Mutex::new(engine));
    let server = Server::start(control, engine.clone()).unwrap_or_else(|e| die(8, format!("the control server: {e}")));
    let addresses: Vec<String> = server.addrs().iter().map(|a| a.to_string()).collect();
    eprintln!("zeeflow-host: listening on {}{}", addresses.join(", "), if LINKED_FAKE { "; built with the FAKE sender: nothing will be sent" } else { "" });

    if s.measure {
        measure::in_the_background(engine.clone(), measured, speeds_file, s.dsd_step, place.dsp.first().copied());
    }

    let mut signal = 0;
    // SAFETY: `stop` is an initialised set; `signal` a valid out pointer.
    unsafe { libc::sigwait(&stop, &mut signal) };
    // The output first: nothing is sent after it is closed. Then the control side.
    let _ = engine.lock().unwrap_or_else(|p| p.into_inner()).mute_and_retire();
    server.stop();
}
