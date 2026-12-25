// SPDX-License-Identifier: MIT
//! The whole host as a user runs it: the program with a config file and the real sender, a FLAC file served over HTTP, commands
//! over the control API, and the reference receiver (`protocol/reference/`) as the target. What the receiver wrote is compared
//! with the music.
//!
//! These tests need the real sender library, python3 and some seconds of real time, so they run only when asked:
//!
//! ```sh
//! ../sender/build.sh --out /var/tmp/zfsender
//! ZF_SENDER_LIB_DIR=/var/tmp/zfsender cargo test -p zeeflow-host --test whole_host -- --ignored
//! ```

#[path = "../../loader/tests/common/flac.rs"]
#[allow(dead_code)]
mod flac;
#[path = "../../loader/tests/common/server.rs"]
#[allow(dead_code)]
mod server;

use flac::{Lies, Spec, encode, encode_samples};
use server::Server;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const REFERENCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../protocol/reference/zeeflow_receiver.py");
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// A program that ends with the test.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Rig {
    server: Server,
    receiver: Running,
    port: String,
    host: Running,
    config: PathBuf,
    control: String,
    wav: PathBuf,
    session: String,
    /// What the receiver says, which it does at the end.
    said: BufReader<std::process::ChildStdout>,
}

/// A port nobody listens on now.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

impl Rig {
    fn new(name: &str, output: &str, receiver_options: &[&str]) -> Rig {
        assert!(!engine_sender::LINKED_FAKE, "this needs the real sender: see the head of tests/whole_host.rs");
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let wav = dir.join(format!("{name}.wav"));
        let (receiver, said, target) = Self::receive(&wav, "0", receiver_options);

        let server = Server::start();
        let control = format!("127.0.0.1:{}", free_port());
        let config = dir.join(format!("{name}.toml"));
        let text = format!(
            "[control]\nlisten = \"{control}\"\ntoken = \"{TOKEN}\"\n[source]\nallow = \"{}\"\n[output.dac]\naddress = \"zeeflow:127.0.0.1:{target}\"\n{output}\n",
            server.origin()
        );
        std::fs::write(&config, text).unwrap();
        // What a run before this one chose.
        let _ = std::fs::remove_file(config.with_extension("state.json"));
        let host = Self::run(&config);
        let mut rig = Rig { server, receiver, port: target, host, config, control, wav, session: String::new(), said };
        let answer = rig.ask("POST", "/v1/session", "{\"client_name\": \"test\"}");
        rig.session = field(&answer, "session_id").trim_matches('"').to_string();
        rig
    }

    /// The receiver, what it says, and its port.
    fn receive(wav: &Path, port: &str, options: &[&str]) -> (Running, BufReader<std::process::ChildStdout>, String) {
        let mut receiver = Command::new("python3")
            .args(["-I", "-B", "-u", REFERENCE, "--bind", "127.0.0.1", "--port", port, "--out"])
            .arg(wav)
            .args(options)
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3");
        let mut said = BufReader::new(receiver.stdout.take().unwrap());
        let receiver = Running(receiver);
        let mut line = String::new();
        said.read_line(&mut line).unwrap();
        let port = line.trim().rsplit(':').next().unwrap().to_string();
        (receiver, said, port)
    }

    fn run(config: &Path) -> Running {
        Running(Command::new(env!("CARGO_BIN_EXE_zeeflow-host")).arg("--config").arg(config).spawn().unwrap())
    }

    /// One call of the control API; the body of a good answer.
    fn ask(&mut self, method: &str, path: &str, body: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut stream = loop {
            match TcpStream::connect(&self.control) {
                Ok(s) => break s,
                Err(e) => {
                    assert!(self.host.0.try_wait().unwrap().is_none(), "the host ended");
                    assert!(Instant::now() < deadline, "the host does not answer: {e}");
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        };
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.control,
            body.len()
        );
        stream.write_all((head + body).as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 20"), "{method} {path}: {answer}");
        answer.split_once("\r\n\r\n").unwrap().1.to_string()
    }

    /// Serves the tracks and starts them as one queue.
    fn start(&mut self, tracks: &[&[u8]]) {
        let mut items = Vec::new();
        for (i, bytes) in tracks.iter().enumerate() {
            self.server.ok(&format!("/t/{i}.flac"), bytes);
            items.push(format!("{{\"item_id\": \"e{i}\", \"url\": \"{}\", \"mime\": \"audio/flac\"}}", self.server.url(&format!("/t/{i}.flac"))));
        }
        let queue = format!(
            "{{\"session_id\": \"{}\", \"command_id\": \"c-0001-play\", \"queue_revision\": 0, \"items\": [{}], \"start\": {{\"item_id\": \"e0\", \"play\": true}}}}",
            self.session,
            items.join(", ")
        );
        self.ask("PUT", "/v1/queue", &queue);
    }

    /// Plays the tracks and returns the words the receiver wrote, once it has played them out. For a receiver with `--once`.
    fn play(mut self, tracks: &[&[u8]]) -> Vec<i32> {
        self.start(tracks);
        self.finish()
    }

    /// Waits until the receiver has played the stream out, and returns its words.
    fn finish(&mut self) -> Vec<i32> {
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.receiver.0.try_wait().unwrap().is_none() {
            let s = self.ask("GET", "/v1/status", "");
            assert_eq!(field(&s, "last_error"), "null", "{s}");
            assert!(Instant::now() < deadline, "it does not end: {s}");
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut said = String::new();
        self.said.read_to_string(&mut said).unwrap();
        assert!(said.contains(" underruns=0 ") && said.contains(" ends_end=1 ") && said.contains("errors_timeout=0"), "{said}");
        // A target that preloads may play faster in a test than the host reckons.
        let s = loop {
            let s = self.ask("GET", "/v1/status", "");
            if field(&s, "state") == "\"stopped\"" || Instant::now() > deadline {
                break s;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!((field(&s, "state"), field(&s, "underruns")), ("\"stopped\"".into(), "0".into()), "{s}");
        self.written().expect("a whole file").1
    }

    /// Ends the receiver; what it said up to here.
    fn target_said(&mut self) -> String {
        let _ = self.receiver.0.kill();
        let mut said = String::new();
        self.said.read_to_string(&mut said).unwrap();
        said
    }

    /// The rate and the words of the last stream; `None` while the receiver still writes it.
    fn written(&self) -> Option<(u32, Vec<i32>)> {
        // 44 bytes of header, then 32-bit stereo. The length is put into the header at the end.
        let wav = std::fs::read(&self.wav).ok().filter(|w| w.len() > 44)?;
        let words = |b: &[u8]| b.chunks_exact(4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).collect();
        if &wav[..4] != b"RIFF" {
            // Native DSD is written as it comes.
            return Some((0, words(&wav)));
        }
        assert_eq!(&wav[36..40], b"data");
        let number = |at: usize| u32::from_le_bytes(wav[at..at + 4].try_into().unwrap());
        (number(40) as usize == wav.len() - 44).then(|| (number(24), words(&wav[44..])))
    }
}

/// The value of a simple field, as text. Enough for these answers.
fn field(json: &str, name: &str) -> String {
    let key = format!("\"{name}\":");
    let at = json.find(&key).unwrap_or_else(|| panic!("no {name} in {json}")) + key.len();
    json[at..].trim_start().split([',', '}']).next().unwrap().trim().to_string()
}

#[track_caller]
fn assert_same(got: &[i32], want: &[i32]) {
    if let Some(i) = got.iter().zip(want).position(|(a, b)| a != b) {
        panic!("word {i} of {} is {}, not {}", want.len(), got[i], want[i]);
    }
    assert_eq!(got.len(), want.len(), "the stream has another length");
}

const DSP_OFF: &str = "max_rate_hz = 192000\nbits = 32\nvolume_start_db = 0";

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn with_dsp_off_the_target_gets_the_file_bit_for_bit() {
    // Two tracks of different word length, one stream.
    let a = encode(&Spec::new(44_100, 16, 2, 100_001));
    let b = encode(&Spec { seed: 2, ..Spec::new(44_100, 24, 2, 70_003) });
    let got = Rig::new("dsp-off", DSP_OFF, &["--once"]).play(&[&a.bytes, &b.bytes]);
    let want: Vec<i32> = a.samples.iter().map(|s| s << 16).chain(b.samples.iter().map(|s| s << 8)).collect();
    assert_same(&got, &want);
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_target_that_preloads_gets_every_bit_too() {
    let a = encode(&Spec::new(96_000, 24, 2, 288_001));
    let got = Rig::new("preload", &format!("{DSP_OFF}\npreload = true"), &["--once", "--preload", "--speed", "20"]).play(&[&a.bytes]);
    assert_same(&got, &a.samples.iter().map(|s| s << 8).collect::<Vec<_>>());
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_tone_goes_through_the_whole_dsp() {
    // At -20 dB, from 44.1 to 352.8 kHz.
    let track = tones(44_100, 132_300);
    let output = "max_rate_hz = 384000\nbits = 24\nfilter = \"kaiser\"\ndither = \"tpdf\"\nprocesses = [\"limiter-patient\"]\nvolume_start_db = -20";
    let got = Rig::new("dsp-on", output, &["--once"]).play(&[&track.bytes]);
    assert_eq!(got.len(), 2 * 132_300 * 8, "every source sample becomes 8");
    assert_tones(&got, 352_800, 0);
}

/// 1 kHz left, 3 kHz right, half of full scale.
fn tone(n: usize, channel: usize, rate: u32) -> f64 {
    0.5 * (std::f64::consts::TAU * [1000.0, 3000.0][channel] * n as f64 / rate as f64).sin()
}

fn tones(rate: u32, frames: usize) -> flac::Flac {
    let samples = (0..2 * frames).map(|i| (tone(i / 2, i % 2, rate) * 8_388_608.0).round() as i32).collect();
    encode_samples(&Spec::new(rate, 24, 2, frames), samples, Lies::default())
}

/// The tones at -20 dB in 24 bits, from frame `from` of the track on.
#[track_caller]
fn assert_tones(got: &[i32], rate: u32, from: usize) {
    // Away from the ends, where the tone is switched on and off, each sample is the tone's own value at that moment: within
    // two steps of 24 bits, which is what the dither may do, and a little for the filter.
    let step = 1.0 / 8_388_608.0;
    let edge = 2 * (rate / 20) as usize;
    let mut worst = 0f64;
    for (i, w) in got.iter().enumerate().take(got.len() - edge).skip(edge) {
        assert_eq!(w & 0xFF, 0, "more than 24 bits");
        worst = worst.max((*w as f64 / 2f64.powi(31) - 0.1 * tone(from + i / 2, i % 2, rate)).abs());
    }
    assert!(worst < 2.5 * step, "off by {:.2} steps of 24 bits", worst / step);
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn another_filter_during_a_play_goes_on_at_the_same_place_and_is_kept() {
    let output = "max_rate_hz = 384000\nbits = 24\nfilter = \"kaiser\"\ndither = \"tpdf\"\nvolume_start_db = -20";
    let mut rig = Rig::new("switch", output, &[]);
    rig.start(&[&tones(44_100, 44_100 * 4).bytes]);
    let seconds = |s: &str| field(s, "position_s").parse::<f64>().unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let before = loop {
        let s = rig.ask("GET", "/v1/status", "");
        if seconds(&s) > 1.0 {
            break s;
        }
        assert!(Instant::now() < deadline, "{s}");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(field(&before, "output_rate_hz"), "352800");

    let choose = "\"choose\": {\"filter_1x\": \"kaiser-long\", \"format\": \"pcm96\"}, \"when\": \"now\"";
    let body = format!("{{\"session_id\": \"{}\", \"command_id\": \"c-0002-dsp\", {choose}}}", rig.session);
    rig.ask("PUT", "/v1/outputs/dac/dsp", &body);
    // The place never goes back, and the length stays known, also while the track loads again.
    let mut place = seconds(&before);
    let after = loop {
        let s = rig.ask("GET", "/v1/status", "");
        assert_eq!(field(&s, "last_error"), "null", "{s}");
        if field(&s, "state") == "\"stopped\"" {
            break s;
        }
        assert!(seconds(&s) >= place - 0.001 && field(&s, "duration_s") == field(&before, "duration_s"), "after {place}: {s}");
        place = seconds(&s);
        assert!(Instant::now() < deadline, "{s}");
        std::thread::sleep(Duration::from_millis(2));
    };
    assert_eq!((field(&after, "play_serial"), field(&after, "underruns")), (field(&before, "play_serial"), "0".into()));
    let (rate, got) = loop {
        match rig.written() {
            Some((88_200, got)) => break (88_200, got),
            other => assert!(Instant::now() < deadline, "the second stream did not come: {:?}", other.map(|o| o.0)),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // The second stream is the rest of the track, to its last sample.
    let from = 4 * rate as usize - got.len() / 2;
    let began = from as f64 / rate as f64 - seconds(&before);
    assert!((0.0..0.5).contains(&began), "it went on {began} s after the place it had reached");
    assert_tones(&got, rate, from);

    // Nothing was left out and nothing came twice: the frames of both streams are the whole track, to one sample of it.
    let frames: Vec<f64> = rig.target_said().lines().filter_map(|l| l.strip_prefix("stream over: ")?.split(' ').next()?.parse().ok()).collect();
    assert_eq!(frames.len(), 2);
    let sum = frames[0] / 8.0 + frames[1] / 2.0;
    assert!((sum - 4.0 * 44_100.0).abs() <= 1.0, "{sum} source samples were heard of {}", 4 * 44_100);

    // The program starts again with the same choice.
    let _ = rig.host.0.kill();
    let _ = rig.host.0.wait();
    rig.host = Rig::run(&rig.config);
    let s = rig.ask("GET", "/v1/outputs/dac/dsp", "");
    assert!(s.contains("\"kept\":true") && s.contains("\"chosen\":\"kaiser-long\"") && s.contains("\"chosen\":\"pcm96\""), "{s}");
}

/// The size of the part of `x` at `hz`.
fn size(x: &[f64], hz: f64, rate: f64) -> f64 {
    let n = x.len() as f64;
    let (s, c) = x.iter().enumerate().fold((0.0, 0.0), |(s, c), (i, x)| {
        let (w, a) = (1.0 - (std::f64::consts::TAU * i as f64 / n).cos(), std::f64::consts::TAU * hz * i as f64 / rate);
        (s + x * w * a.sin(), c + x * w * a.cos())
    });
    2.0 * f64::hypot(s, c) / n
}

/// The DSD of one channel, first bit first, out of the words the receiver wrote.
fn dsd_bytes(words: &[i32], way: &str, channel: usize) -> Vec<u8> {
    let words = words.iter().skip(channel).step_by(2);
    if way == "native" {
        return words.flat_map(|w| w.to_le_bytes()).collect();
    }
    let frame = |(i, w): (usize, &i32)| {
        let [_, late, early, marker] = w.to_le_bytes();
        assert_eq!(marker, [0x05, 0xFA][i % 2], "the marker of frame {i}");
        [early, late]
    };
    words.enumerate().flat_map(frame).collect()
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn dsd_inside_a_flac_file_arrives_bit_for_bit() {
    // One second of any bits, in frames that carry the marks of DoP.
    let frames = 176_400;
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as u16
    };
    let samples: Vec<i32> = (0..2 * frames).map(|i| i32::from_le_bytes([0, noise() as u8, noise() as u8, [0x05, 0xFA][i / 2 % 2]]) >> 8).collect();
    let track = encode_samples(&Spec::new(176_400, 24, 2, frames), samples.clone(), Lies::default());
    for way in ["native", "dop"] {
        let output = format!("max_rate_hz = 192000\nbits = 24\nfilter = \"deep-linear\"\nprocesses = [\"limiter-patient\"]\nvolume_min_db = -3\nvolume_max_db = -3\nvolume_start_db = -3\ndsd = \"{way}\"\nformat = \"follow\"\ndop_input = true\ndirect_dsd = true");
        let mut rig = Rig::new(&format!("direct-{way}"), &output, &["--once"]);
        rig.start(&[&track.bytes]);
        let words = rig.finish();
        for channel in 0..2 {
            let got = dsd_bytes(&words, way, channel);
            let want: Vec<u8> = samples.iter().skip(channel).step_by(2).flat_map(|s| [(s >> 8) as u8, *s as u8]).collect();
            // The sender puts 100 ms of silence before the music and 20 ms after it.
            let lead = 176_400 / 10 * 2;
            assert!(got[lead..lead + want.len()] == want, "{way}: other bits");
            assert!(got[..lead].iter().chain(&got[lead + want.len()..]).all(|b| *b == 0x69), "{way}: silence around the music");
        }
    }
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn dsd_arrives_native_and_inside_pcm() {
    let track = tones(44_100, 44_100);
    for (way, name, frame_hz) in [("native", "dsd-native", 352_800usize), ("dop", "dsd-dop", 705_600)] {
        let output = format!("max_rate_hz = 768000\nbits = 24\nfilter = \"kaiser\"\nprocesses = [\"limiter-patient\"]\nvolume_start_db = -20\ndsd = \"{way}\"\nmodulator = \"seven-pair\"\nformat = \"dsd256\"");
        let mut rig = Rig::new(name, &output, &["--once"]);
        rig.start(&[&track.bytes]);
        let words = rig.finish();
        // The host ends the noise without a click in 17,704 bytes of each channel, 12.5 ms. The sender puts 100 ms of silence before all that and 20 ms after it.
        let ending = 17_704 * 8 / (11_289_600 / frame_hz);
        assert_eq!(words.len() / 2, frame_hz + ending + frame_hz / 10 + frame_hz / 50, "{way}");
        for (channel, hz) in [1000.0, 3000.0].into_iter().enumerate() {
            let bits: Vec<f64> = dsd_bytes(&words, way, channel).iter().flat_map(|b| (0..8).rev().map(move |i| if b >> i & 1 == 1 { 1.0 } else { -1.0 })).collect();
            let (rate, lead) = (11_289_600.0, 1_128_960);
            assert!(size(&bits[..lead / 2], hz, rate) < 1e-4, "{way}: it does not begin with silence");
            // Half of full scale at -20 dB, at 50 % modulation for full scale.
            let level = size(&bits[lead..lead + 11_289_600], hz, rate);
            assert!((level / 0.025 - 1.0).abs() < 0.001, "{way}, {hz} Hz: {level}");
        }
    }
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_tone_setup_from_the_config_is_heard() {
    // Beside the config, as its relative path says. 1 kHz is left, 3 kHz is right: only left has the bell.
    std::fs::write(Path::new(env!("CARGO_TARGET_TMPDIR")).join("my.tone"), "pipe in0 > peak f=1000 q=1 g=-6 > out0\npipe in1 > out1\n").unwrap();
    // Behind the volume at the output's rate, and ahead of the filter at the file's.
    for (name, rate, lists) in [
        ("tone", 44_100, "max_rate_hz = 44100\nprocesses = [\"my-room\", \"limiter\"]"),
        ("tone-ahead", 352_800, "max_rate_hz = 384000\nfilter = \"deep-linear\"\nsource_processes = [\"my-room\"]\nprocesses = [\"limiter\"]"),
    ] {
        let mut rig = Rig::new(name, &format!("bits = 24\nvolume_max_db = 0\nvolume_start_db = 0\n{lists}\n[tone]\nmy-room = \"my.tone\""), &["--once"]);
        rig.start(&[&tones(44_100, 44_100).bytes]);
        let words = rig.finish();
        assert_eq!(words.len(), 2 * rate, "{name}: the length of the music");
        for (channel, hz, want) in [(0, 1000.0, 0.5 * 10f64.powf(-6.0 / 20.0)), (1, 3000.0, 0.5)] {
            let x: Vec<f64> = words.iter().skip(channel).step_by(2).map(|w| *w as f64 / 2_147_483_648.0).collect();
            let level = size(&x, hz, rate as f64);
            assert!((level / want - 1.0).abs() < 0.001, "{name}, {hz} Hz: {level}, not {want}");
        }
    }
}

/// The listener's way over the control API: this volume is right, then 20 dB softer. What arrives has the bass of 9.6 dB more, and the middle as the
/// volume says; and the program remembers it.
#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn loudness_follows_the_volume_to_the_target() {
    let mut rig = Rig::new("loudness", "max_rate_hz = 44100\nbits = 24\nvolume_max_db = 0\nvolume_start_db = -10", &["--once"]);
    let rate = 44_100;
    let samples = (0..2 * 5 * rate).map(|i| (0.5 * (std::f64::consts::TAU * [50.0, 1000.0][i % 2] * (i / 2) as f64 / rate as f64).sin() * 8_388_608.0).round() as i32).collect();
    rig.start(&[&encode_samples(&Spec::new(rate as u32, 24, 2, 5 * rate), samples, Lies::default()).bytes]);
    let body = format!("{{\"session_id\": \"{}\", \"command_id\": \"c-0002-loud\", \"choose\": {{\"loudness\": \"here\"}}}}", rig.session);
    let s = rig.ask("PUT", "/v1/outputs/dac/dsp", &body);
    assert!(s.contains("\"from-10\""), "{s}");
    rig.ask("PUT", "/v1/outputs/dac/volume", "{\"level_db\": -30.0}");
    let words = rig.finish();
    // Behind the end the bass rings out for 0.1 s.
    assert_eq!(words.len(), 2 * (5 * rate + rate / 10));
    for (channel, hz, more) in [(0, 50.0, 9.6), (1, 1000.0, -0.1)] {
        let x: Vec<f64> = words[2 * 4 * rate..].iter().skip(channel).step_by(2).map(|w| *w as f64 / 2_147_483_648.0).take(rate * 9 / 10).collect();
        let got = 20.0 * (size(&x, hz, rate as f64) / 0.5).log10();
        assert!((got - (-30.0 + more)).abs() < 0.1, "{hz} Hz: {got} dB, not {}", -30.0 + more);
    }
    let _ = rig.host.0.kill();
    let _ = rig.host.0.wait();
    rig.host = Rig::run(&rig.config);
    let s = rig.ask("GET", "/v1/outputs/dac/dsp", "");
    assert!(s.contains("\"chosen\":\"from-10\""), "{s}");
}

#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_switch_that_takes_long_shows_the_place_all_the_time() {
    let mut rig = Rig::new("slow-switch", "max_rate_hz = 384000\nbits = 24\nfilter = \"kaiser\"", &[]);
    rig.start(&[&tones(44_100, 44_100 * 4).bytes]);
    let place = |s: &str| field(s, "position_s").parse::<f64>().unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut before = rig.ask("GET", "/v1/status", "");
    while place(&before) < 1.0 {
        assert!(Instant::now() < deadline, "{before}");
        std::thread::sleep(Duration::from_millis(20));
        before = rig.ask("GET", "/v1/status", "");
    }
    // 16 million taps at the lowest rate: most of a second to make.
    let choose = "\"choose\": {\"filter_1x\": \"sinh-sinc-16m\", \"format\": \"pcm96\"}, \"when\": \"now\"";
    let body = format!("{{\"session_id\": \"{}\", \"command_id\": \"c-0002-dsp\", {choose}}}", rig.session);
    rig.ask("PUT", "/v1/outputs/dac/dsp", &body);
    let (mut last, mut loading) = (place(&before), 0);
    loop {
        let s = rig.ask("GET", "/v1/status", "");
        let state = field(&s, "state");
        assert!(place(&s) >= last - 0.001 && place(&s) < 4.0 && field(&s, "duration_s") == field(&before, "duration_s"), "after {last}: {s}");
        last = place(&s);
        match &state[..] {
            "\"loading\"" => loading += 1,
            _ if loading > 0 && field(&s, "output_rate_hz") == "88200" => break,
            _ => {}
        }
        assert!(Instant::now() < deadline, "{s}");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(loading > 10, "only {loading} looks at the switch itself");
}

/// A target that loads the stream into its memory, plays it from there, and has no connection by then.
#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_target_that_preloads_does_what_the_host_says() {
    const PRELOAD: &str = "max_rate_hz = 768000\nbits = 24\nfilter = \"kaiser\"\npreload = true";
    let command = |rig: &Rig, rest: &str| format!("{{\"session_id\": \"{}\", \"command_id\": \"c-0002-xxxx\"{rest}}}", rig.session);
    let until = |rig: &mut Rig, state: &str| {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let s = rig.ask("GET", "/v1/status", "");
            if field(&s, "state") == format!("\"{state}\"") {
                return s;
            }
            assert!(Instant::now() < deadline, "it is never {state}: {s}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let long = tones(44_100, 44_100 * 120).bytes;
    let loading = |rig: &mut Rig| {
        rig.start(&[&long]);
        let deadline = Instant::now() + Duration::from_secs(30);
        while field(&rig.ask("GET", "/v1/status", ""), "output_rate_hz") == "null" {
            assert!(Instant::now() < deadline, "the stream does not begin");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Some of it is in the target's memory then.
        std::thread::sleep(Duration::from_millis(200));
        let s = rig.ask("GET", "/v1/status", "");
        assert_eq!((field(&s, "state"), field(&s, "position_s"), field(&s, "output_rate_hz")), ("\"loading\"".into(), "0".into(), "705600".into()), "this test wants it to be loading still: {s}");
    };

    // A stop while it loads: it never plays.
    let mut rig = Rig::new("far-stop", PRELOAD, &["--preload"]);
    loading(&mut rig);
    rig.ask("POST", "/v1/stop", &command(&rig, ""));
    let s = rig.ask("GET", "/v1/status", "");
    assert_eq!((field(&s, "state"), field(&s, "last_error")), ("\"stopped\"".into(), "null".into()));
    std::thread::sleep(Duration::from_millis(300));
    let said = rig.target_said();
    assert!(said.contains(" dropped, ") && !said.contains("playing"), "{said}");

    // A switch while it loads: it drops that and loads again, from the beginning.
    let mut rig = Rig::new("far-switch", PRELOAD, &["--preload"]);
    loading(&mut rig);
    let choose = ", \"choose\": {\"format\": \"pcm96\"}, \"when\": \"now\"";
    rig.ask("PUT", "/v1/outputs/dac/dsp", &command(&rig, choose));
    let s = until(&mut rig, "playing");
    assert_eq!((field(&s, "last_error"), field(&s, "output_rate_hz")), ("null".into(), "88200".into()));
    // Now it plays, and a stop does not reach it. The host says so.
    rig.ask("POST", "/v1/stop", &command(&rig, "").replace("0002", "0003"));
    let s = rig.ask("GET", "/v1/status", "");
    assert_eq!((field(&s, "state"), field(&s, "last_error")), ("\"stopped\"".into(), "null".into()));
    assert!((100..=120).contains(&field(&s, "plays_on_s").parse::<u32>().unwrap()), "{s}");
    let said = rig.target_said();
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines.len() == 2 && lines[0].contains(" dropped, ") && lines[1].starts_with(&format!("preloaded {} frames", 120 * 88_200)), "{said}");

    // The target is restarted, which silences it. The host cannot know that, but it tries: the play works, and nothing is left of the old one.
    drop(std::mem::replace(&mut rig.receiver, Running(Command::new("true").spawn().unwrap())));
    let (receiver, said, _) = Rig::receive(&rig.wav, &rig.port, &["--preload"]);
    (rig.receiver, rig.said) = (receiver, said);
    assert_ne!(field(&rig.ask("GET", "/v1/status", ""), "plays_on_s"), "null");
    rig.ask("POST", "/v1/transport", &command(&rig, ", \"action\": \"play\"").replace("0002", "0004"));
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut gone = false;
    loop {
        let s = rig.ask("GET", "/v1/status", "");
        assert_eq!(field(&s, "last_error"), "null", "{s}");
        if field(&s, "state") == "\"playing\"" {
            break;
        }
        // The figure of the old play ends as soon as the target takes the new one.
        gone |= field(&s, "plays_on_s") == "null";
        assert!(!gone || field(&s, "plays_on_s") == "null", "{s}");
        assert!(Instant::now() < deadline, "it does not play: {s}");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(gone, "the old play counts on");

    // Two tracks of two rates: each is played to its end, and shown while it plays.
    let mut rig = Rig::new("far-two", PRELOAD, &["--preload"]);
    rig.start(&[&tones(44_100, 44_100 * 2).bytes, &tones(48_000, 48_000 * 2).bytes]);
    let began = Instant::now();
    let mut seen = Vec::new();
    loop {
        let s = rig.ask("GET", "/v1/status", "");
        assert_eq!(field(&s, "last_error"), "null", "{s}");
        let now = (field(&s, "state"), field(&s, "current_item_id"));
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        if seen.len() > 2 && field(&s, "state") == "\"stopped\"" {
            break;
        }
        assert!(began.elapsed().as_secs() < 30, "{s}");
        std::thread::sleep(Duration::from_millis(5));
    }
    let seen: Vec<String> = seen.iter().map(|(state, item)| format!("{state} {item}").replace('"', "")).collect();
    assert_eq!(seen, ["loading e0", "playing e0", "loading e1", "playing e1", "stopped e1"]);
    std::thread::sleep(Duration::from_millis(500));
    let said = rig.target_said();
    assert_eq!(said.matches("played to the end").count(), 2, "{said}");
}

/// A blind test as a player runs it: both versions made beside the music, a check left out, rounds to the end. What reached the target in the last ten seconds
/// is the one passage over and over, either as A or 0.5 dB softer as B, without a gap; the host's answers say which of them X was only when it is over.
#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn a_blind_test_reaches_the_target_without_a_gap_and_opens_its_order_at_the_end() {
    let output = "max_rate_hz = 96000\nbits = 24\nfilter = \"deep-linear\"\ndither = \"triangular\"\nprocesses = [\"limiter-patient\"]\nvolume_start_db = -20";
    let mut rig = Rig::new("blind", output, &[]);
    rig.start(&[&tones(44_100, 44_100 * 20).bytes]);
    let session = rig.session.clone();
    let mut count = 0;
    let mut tell = |rig: &mut Rig, method: &str, body: &str| {
        count += 1;
        rig.ask(method, "/v1/listening-test", &format!("{{\"session_id\": \"{session}\", \"command_id\": \"c-blind-{count:04}\", {body}}}"))
    };
    let deadline = Instant::now() + Duration::from_secs(120);
    while field(&rig.ask("GET", "/v1/status", ""), "output_rate_hz") != "88200" {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    tell(&mut rig, "PUT", "\"b\": {\"volume_db\": -0.5}, \"passage\": {\"from_s\": 2, \"to_s\": 4}");
    let ready = loop {
        let s = rig.ask("GET", "/v1/listening-test", "");
        assert!(field(&s, "stage") != "\"failed\"" && Instant::now() < deadline, "{s}");
        if field(&s, "stage") == "\"ready\"" {
            break s;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(field(&ready, "same"), "false");
    let begun = tell(&mut rig, "POST", "\"do\": \"begin\", \"task\": \"abx\", \"rounds\": 16");
    let seal = field(&begun, "seal");
    tell(&mut rig, "POST", "\"do\": \"skip_check\"");
    let over = loop {
        assert!(Instant::now() < deadline);
        for button in ["a", "b", "x"] {
            let s = tell(&mut rig, "POST", &format!("\"do\": \"listen\", \"button\": \"{button}\""));
            assert!(field(&s, "result") == "null" && field(&s, "playing") == "true", "{s}");
            // Only what has been heard counts: until then what was made before it still goes out.
            while field(&rig.ask("GET", "/v1/listening-test", ""), "heard") != "true" {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let s = tell(&mut rig, "POST", "\"do\": \"answer\", \"button\": \"b\"");
        if field(&s, "stage") == "\"over\"" {
            break s;
        }
    };
    // Whoever has the key can check the seal that was shown before the first round.
    let key = over.split("\"key\":\"").nth(1).unwrap().split('"').next().unwrap();
    assert_eq!(format!("\"{}\"", engine_blind::sha256_hex(key.as_bytes())), seal);
    let status = rig.ask("GET", "/v1/status", "");
    assert_eq!((field(&status, "underruns"), field(&status, "last_error")), ("0".into(), "null".into()), "{status}");
    // The test was a stream of its own: the last one, if everything stops here. Closing it would begin another with the music in a pause.
    rig.ask("POST", "/v1/stop", &format!("{{\"session_id\": \"{session}\", \"command_id\": \"c-blind-stop\"}}"));
    let got = loop {
        match rig.written() {
            Some((88_200, got)) => break got,
            other => assert!(Instant::now() < deadline, "the stream of the test did not end: {:?}", other.map(|o| o.0)),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // Left is a tone of 1 kHz at -26 dBFS, in B 0.5 dB softer: in each window of 50 ms of the test, away from the silences, one of these two, or between them during a switch.
    let window = 4410;
    let size = |w: &[i32]| (w.iter().step_by(2).map(|x| (*x as f64 / 2f64.powi(31)).powi(2)).sum::<f64>() / (w.len() / 2) as f64 * 2.0).sqrt();
    let levels: Vec<f64> = got.chunks_exact(2 * window).map(|w| 20.0 * size(w).max(1e-9).log10()).collect();
    let near = |db: f64| levels.iter().filter(|l| (**l - db).abs() < 0.02).count();
    println!("{} s; windows at A's level {}, at B's {}", got.len() / 2 / 88_200, near(-26.02), near(-26.52));
    assert!(near(-26.02) > 20 && near(-26.52) > 20 && levels.iter().all(|l| *l < -26.0), "{levels:?}");
    let said = rig.target_said();
    assert!(!said.contains("underrun") || said.lines().filter(|l| l.contains("underruns=")).all(|l| l.contains("underruns=0")), "{said}");
}

/// The whole way with changes in what waits: level, mute, pause, resume, a seek and the next track over the control API. A constant shows every step there is.
#[test]
#[ignore = "needs the real sender: see the head of the file"]
fn changes_in_what_waits_arrive_as_one_stream_without_a_step() {
    let rate = 44_100;
    let constant = |frames: usize, value: i32| encode_samples(&Spec::new(rate as u32, 24, 2, frames), vec![value; 2 * frames], Lies::default());
    let (a, b) = (constant(20 * rate, 4_194_304), constant(2 * rate, 2_097_152));
    let mut rig = Rig::new("in-buffer", &format!("{DSP_OFF}\nchanges = \"in-buffer\"\nsoft_edges = true"), &["--once"]);
    rig.start(&[&a.bytes, &b.bytes]);
    let wait = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
    wait(700);
    let session = rig.session.clone();
    let mut number = 1;
    let mut ask = |rig: &mut Rig, method: &str, path: &str, more: &str| {
        number += 1;
        rig.ask(method, path, &format!("{{\"session_id\": \"{session}\", \"command_id\": \"c-{number:04}-test\"{more}}}"));
    };
    for (from, to) in [(0, -20), (-20, -60), (-60, -3), (-3, 0)] {
        ask(&mut rig, "PUT", "/v1/outputs/dac/volume", &format!(", \"level_db\": {to}, \"from_db\": {from}, \"allow_large_step\": true"));
        wait(300);
    }
    for what in ["\"pause\"", "\"play\", \"item_id\": \"e0\"", "\"seek\", \"item_id\": \"e0\", \"position_s\": 12.0", "\"play\", \"item_id\": \"e1\""] {
        ask(&mut rig, "POST", "/v1/transport", &format!(", \"action\": {what}"));
        wait(400);
    }
    let got: Vec<f64> = rig.finish().iter().step_by(2).map(|w| *w as f64 / 2f64.powi(31)).collect();
    // Every way takes 60 ms or longer, also the first and the last: no two samples are further apart than its steepest place.
    let steepest = [&[0.0], &got[..], &[0.0]].concat().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    println!("the steepest step: {steepest:e} of full scale");
    assert!(steepest < 0.5 * 2.2 / (0.06 * rate as f64), "{steepest}");
    assert!(got.iter().all(|x| (0.0..=0.5).contains(x)));
    assert!(got.iter().filter(|x| **x == 0.0).count() > rate / 5, "the pause");
    // The second track to its last sample, and the way out behind it.
    let end = got.len() - 3528;
    assert_eq!(got[end - rate..end], vec![0.25; rate]);
    assert!(got[end] < 0.25);
}
