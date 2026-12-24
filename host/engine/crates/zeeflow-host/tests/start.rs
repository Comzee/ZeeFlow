// SPDX-License-Identifier: MIT
//! The program starts every time, with its threads on processors of their own. It once looked for its DSP threads before they
//! had taken their names, and then ended itself now and then.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn thirty_starts_in_a_row() {
    let config = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("start.toml");
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = format!(
        "[control]\nlisten = \"127.0.0.1:{port}\"\n[source]\nallow = \"http://127.0.0.1:1\"\n\
         [threads]\nmain_cpu = \"first\"\ndsp_cpus = \"middle\"\noutput_cpu = \"last\"\n\
         [output.dac]\naddress = \"zeeflow:127.0.0.1:18900\"\nmax_rate_hz = 768000\nbits = 24\nfilter = \"kaiser\"\n"
    );
    std::fs::write(&config, text).unwrap();
    for n in 1..=30 {
        let mut host = Command::new(env!("CARGO_BIN_EXE_zeeflow-host")).arg("--config").arg(&config).stderr(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(host.stderr.take().unwrap()).read_line(&mut line).unwrap();
        let _ = host.kill();
        let _ = host.wait();
        assert!(line.contains("listening on"), "start {n}: {line}");
    }
}
