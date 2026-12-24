// SPDX-License-Identifier: MIT
//! A host without sound, to write and test a player against: the real control server over the fake engine, in real time.
//!
//! `cargo run -p engine-control --features fake --bin fake-host -- [--preload] [port] [token]`
//!
//! Two outputs, `speakers` (starts at -16 dB) and `headphones` (-20 dB). Every `http://` address "plays" for its `duration_s`, or
//! three minutes; one that contains `fail` cannot be fetched. Nothing is fetched. It prints its address and ends when its
//! standard input does, so a test that started it cannot leave it behind. With `--preload` the target of `headphones` plays from its memory.

use engine_control::engine::{Id, Output, OutputLimits, PlayErrorCode};
use engine_control::fake::{FakeEngine, Track};
use engine_control::host::OutputConfig;
use engine_control::server::{Config, Server, PORT};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    let preload = std::env::args().any(|a| a == "--preload");
    let mut args = std::env::args().skip(1).filter(|a| a != "--preload");
    let port = args.next().map_or(PORT, |p| p.parse().expect("the first argument is a port"));
    let output = |id: &str, name: &str, start: f32| OutputConfig {
        id: Id::new(id).unwrap(),
        name: name.into(),
        limits: OutputLimits::new(-60.0, 0.0, start).unwrap(),
        max_step_up_db: 6.0,
        max_rate_hz: None,
    };
    let outputs = vec![output("speakers", "Speakers", -16.0), output("headphones", "Headphones", -20.0)];
    let mut fake = FakeEngine::new(outputs.iter().map(|o| o.limits).collect());
    fake.unknown_plays = Some(180.0);
    fake.slow_loads = true;
    fake.preload[1] = preload;
    let engine = Arc::new(Mutex::new(fake));
    let mut config = Config::new("fake host", outputs);
    config.start = Output(0);
    config.listen[0].addr.set_port(port);
    config.token = args.next();
    let server = Server::start(config, engine.clone()).expect("start");
    println!("http://{}/v1", server.addrs()[0]);
    std::thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            let mut e = engine.lock().unwrap_or_else(|e| e.into_inner());
            e.fail_addresses_with("fail", Track::Fails(PlayErrorCode::FetchFailed));
            e.finish_load();
            e.advance(last.elapsed().as_secs_f64());
            last = Instant::now();
        }
    });
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    server.stop();
}
