// SPDX-License-Identifier: MIT
//! `--room` and `--room-sweep` as a listener uses them, and the setup that comes out of it in the host's list, with the limiter
//! behind it, fed the worst music there is.

use dsp_api::{Kind, Setup};
use std::path::{Path, PathBuf};
use std::process::Command;

const RATE: u32 = 4000;

fn wav(path: &Path, x: &[f64]) {
    let bytes = (x.len() * 8) as u32;
    let mut f = b"RIFF".to_vec();
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x03\0\x01\0");
    f.extend(RATE.to_le_bytes());
    f.extend((RATE * 8).to_le_bytes());
    f.extend(b"\x08\0\x40\0data");
    f.extend(bytes.to_le_bytes());
    x.iter().for_each(|x| f.extend(x.to_le_bytes()));
    std::fs::write(path, f).unwrap();
}
/// Four resonances over a direct sound, a little different at each of four places.
fn measured(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    for place in 1..=4 {
        for (s, side) in ["left", "right"].iter().enumerate() {
            let x: Vec<f64> = (0..10_000)
                .map(|i| {
                    let t = i as f64 / RATE as f64 - 0.01;
                    let modes: [(f64, f64, f64); 4] = [(42.0, 6.0, 0.05), (57.0, 7.0, 0.04), (83.0, 9.0, -0.05), (121.0, 11.0, 0.04)];
                    let ring: f64 = modes.iter().enumerate().map(|(k, (f, d, a))| a * (1.0 + 0.1 * ((place * (k + 2) + s) as f64).sin()) * (-d * t).exp() * (std::f64::consts::TAU * f * t).sin()).sum();
                    if t < 0.0 { 0.0 } else { ring + if i == 40 { 1.0 } else { 0.0 } }
                })
                .collect();
            wav(&folder.join(format!("{side}-{place}.wav")), &x);
        }
    }
    folder
}
fn host(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_zeeflow-host")).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn a_room_is_made_chosen_and_held_by_the_limiter() {
    let folder = measured("host room");
    let at = folder.to_str().unwrap();
    let (code, out, err) = host(&["--room", at, "low=30"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Resonances") && out.contains("[tone]\nmy-room = "), "{out}");
    // What it says to write into the config is what the config takes.
    let line = out.lines().find(|l| l.starts_with("my-room = ")).unwrap();
    let config = format!("[source]\nallow = [\"http://192.168.1.10:8878\"]\n[tone]\n{line}\n[output.dac]\naddress = \"zeeflow:192.168.1.50:18900\"\nmax_rate_hz = 192000\nbits = 24\nprocesses = [\"my-room\", \"limiter-patient\"]\n");
    let settings = zeeflow_host::config::Settings::parse(&config).unwrap();
    let mut registry = zeeflow_host::parts();
    let lines = zeeflow_host::add_tone(&mut registry, &settings.tone, Path::new("/")).unwrap();
    assert!(lines[0].starts_with("my-room: "), "{lines:?}");
    assert!(registry.has(Kind::Process, "my-room"));

    // The worst music: full level all the time, with the signs of the filter's own response turned round, so that everything adds
    // up at one moment. Then noise of full level with broken samples in it. The limiter holds both.
    let about = Setup { rate_hz: 48_000, bits: 24, channels: 2 };
    let make = || registry.process("my-room").unwrap()(&about).unwrap();
    let mut response = vec![0.0; 48_000];
    response[0] = 1.0;
    make()[0].process(&mut response);
    let mut music: Vec<f64> = response.iter().rev().map(|x| if *x < 0.0 { -1.0 } else { 1.0 }).collect();
    let mut random = 5u32;
    music.extend((0..48_000).map(|_| { random = random.wrapping_mul(1664525).wrapping_add(1013904223); if random >> 31 == 0 { 1.0 } else { -1.0 } }));
    for (i, x) in [f64::NAN, f64::INFINITY, 1e300, -1e300].into_iter().enumerate() {
        music[60_000 + 5000 * i] = x;
    }
    let (mut room, mut limiter) = (make(), registry.linked_process("limiter-patient").unwrap()(&about).unwrap());
    let (mut left, mut right) = (music.clone(), music);
    let mut ahead = 0.0f64;
    for (l, r) in left.chunks_mut(480).zip(right.chunks_mut(480)) {
        room[0].process(l);
        room[1].process(r);
        ahead = l.iter().chain(&*r).fold(ahead, |a, x| a.max(x.abs()));
        limiter.process(&mut [l, r]);
        assert!(l.iter().chain(&*r).all(|x| x.abs() <= 1.0), "over full scale behind the limiter");
    }
    assert!(ahead > 1.2, "nothing for the limiter to do ({ahead}), so this test says nothing");
}

#[test]
fn what_cannot_be_done_is_said() {
    let folder = measured("host room few");
    std::fs::remove_file(folder.join("left-1.wav")).unwrap();
    std::fs::remove_file(folder.join("left-2.wav")).unwrap();
    let at = folder.to_str().unwrap();
    let (code, out, err) = host(&["--room", at]);
    assert!(code == 9 && out.is_empty() && err.contains("at least 3"), "{code} {out} {err}");
    assert_eq!(host(&["--room", at, "loud=yes"]).0, 9);
    assert_eq!(host(&["--room"]).0, 2);
    let file = folder.join("sweep.wav");
    let file = file.to_str().unwrap();
    assert_eq!(host(&["--room-sweep", file, "12345"]).0, 9);
    assert_eq!(host(&["--room-sweep", file, "44100"]).0, 0);
    let w = dsp_tone::wav::read(Path::new(file), 0).unwrap();
    assert!(w.rate == 44_100 && w.channels == 2 && w.samples.iter().all(|x| x.abs() < 0.26));
}
