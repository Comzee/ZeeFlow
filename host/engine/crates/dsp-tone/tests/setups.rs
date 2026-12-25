// SPDX-License-Identifier: MIT
//! The text format and the engine it sets up.
mod common;
use common::*;
use std::path::Path;
use dsp_tone::matrix::{design, peak_gain_db, response, Matrix};
use dsp_tone::output::{alignment, dsd_alignment, OutputStage};
use dsp_tone::setup::Setup;
use dsp_tone::{eqfile, from_db};

fn setup(text: &str) -> Setup {
    Setup::parse(text, Path::new(".")).unwrap()
}
fn run(m: &mut Matrix, input: &[Vec<f64>], outputs: usize, block: usize) -> Vec<Vec<f64>> {
    let n = input[0].len();
    let mut out = vec![vec![0.0; n]; outputs];
    for at in (0..n).step_by(block) {
        let end = n.min(at + block);
        let i: Vec<&[f64]> = input.iter().map(|x| &x[at..end]).collect();
        let mut o: Vec<&mut [f64]> = out.iter_mut().map(|x| &mut x[at..end]).collect();
        m.process(&i, &mut o);
    }
    out
}
/// Levels exactly as written.
fn matrix(text: &str, rate: u32) -> Matrix {
    Matrix::new(&Setup { no_trim: true, ..setup(text) }, rate, 2, 2, 0.0).unwrap()
}

#[test]
fn routing_gains_and_polarity() {
    let mut m = matrix("pipe in0 > out0\npipe -1*in1 > out0 - 0.5*out1\npipe in0 - -6dB*in1 > gain 2 > out1 # comment", 48_000);
    let (l, r) = (Noise(1).vec(1000), Noise(2).vec(1000));
    let y = run(&mut m, &[l.clone(), r.clone()], 2, 333);
    for i in 0..1000 {
        assert!((y[0][i] - (l[i] - r[i])).abs() < 1e-15);
        assert!((y[1][i] - (0.5 * r[i] + 2.0 * (l[i] - from_db(-6.0) * r[i]))).abs() < 1e-14);
    }
    assert_eq!(m.delay(), 0);
}

#[test]
fn mid_and_side_come_back_as_left_and_right() {
    let text = |stage: &str| format!("pipe 0.5*in0 + 0.5*in1 > {stage} out0 + out1\npipe 0.5*in0 - 0.5*in1 > out0 - out1");
    let (l, r) = (Noise(1).vec(500), Noise(2).vec(500));
    let y = run(&mut matrix(&text(""), 48_000), &[l.clone(), r.clone()], 2, 100);
    assert!((0..500).all(|i| (y[0][i] - l[i]).abs() < 1e-15 && (y[1][i] - r[i]).abs() < 1e-15));
    // A mid-only filter leaves pure side alone.
    let minus: Vec<f64> = l.iter().map(|x| -x).collect();
    let y = run(&mut matrix(&text("peak f=1000 q=1 g=12 >"), 48_000), &[l.clone(), minus.clone()], 2, 100);
    assert!((0..500).all(|i| (y[0][i] - l[i]).abs() < 1e-15 && (y[1][i] - minus[i]).abs() < 1e-15));
}

#[test]
fn pipes_of_different_length_stay_in_step() {
    // One output runs plain, the other through a linear-phase filter that leaves a tone at 10 kHz as it is.
    let mut m = matrix("options fir=linear\npipe in0 > out0\npipe in0 > peak f=200 q=1 g=6 > out1", 44_100);
    let x: Vec<f64> = (0..30_000).map(|i| 0.5 * (omega(10_000.0, 44_100) * i as f64).sin()).collect();
    let y = run(&mut m, &[x.clone(), x.clone()], 2, 512);
    let d = m.delay();
    assert!(d > 0);
    assert!((d..30_000).all(|i| y[0][i].to_bits() == x[i - d].to_bits()), "the plain one is a copy");
    let apart = (2 * d + 5000..30_000).map(|i| (y[1][i] - y[0][i]).abs()).fold(0.0, f64::max);
    println!("common delay {d} samples; difference {:.1} dB", db(apart));
    assert!(apart < 5e-4);
}

#[test]
fn delays_in_all_units() {
    let first = |text: &str, rate| {
        let mut m = matrix(&format!("pipe in0 > out1\npipe in0 > {text} > out0"), rate);
        let mut x = vec![0.0; 4000];
        x[0] = 1.0;
        let y = run(&mut m, &[x.clone(), x], 2, 4000);
        let at = |y: &[f64]| (0..4000).max_by(|a, b| y[*a].abs().total_cmp(&y[*b].abs())).unwrap();
        at(&y[0]) - at(&y[1])
    };
    assert_eq!(first("delay 100samples", 48_000), 100);
    assert_eq!(first("delay 2.5ms", 48_000), 120);
    assert_eq!(first("delay 3.43956m", 48_000), 480);
    assert_eq!(first("delay 100cm speed=400", 48_000), 120);
    assert_eq!(first("delay 10us > delay 1samples", 768_000), 9); // 8.68 samples, off by 0.4 us
}

#[test]
fn filters_can_be_compared_with_nothing() {
    let mut m = matrix("options fir=linear\npipe in0 > gain -6dB > hshelf f=3000 g=12 > out0", 48_000);
    let x = Noise(5).vec(40_000);
    m.set_filters(false);
    let y = run(&mut m, &[x.clone(), x.clone()], 2, 777);
    let d = m.delay();
    assert!((d + 1000..40_000).all(|i| (y[0][i] - from_db(-6.0) * x[i - d]).abs() < 1e-15), "off: only gain and delay");
    // whole periods, so that the second run continues the first
    let tone: Vec<f64> = (0..48_000).map(|i| (omega(1000.0, 48_000) * i as f64).sin()).collect();
    m.reset();
    m.set_filters(true);
    let mut out = run(&mut m, &[tone.clone(), tone.clone()], 2, 512).swap_remove(0);
    let steady = out[10_000..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    m.set_filters(false);
    out = run(&mut m, &[tone.clone(), tone], 2, 512).swap_remove(0);
    let step = out.windows(2).skip(1).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    println!("largest step between samples: steady {steady:.5}, while switching {step:.5}");
    assert!(step < 1.02 * steady, "no click");
}

/// Switched back while the fade still runs, the filters finish it first: a corner in the fade would click.
#[test]
fn a_quick_change_of_mind_does_not_click() {
    let go = |moments: &[usize], block: usize| {
        let mut m = matrix("pipe in0 > lshelf f=105 q=0.7 g=6 > out0", 48_000);
        let x: Vec<f64> = (0..24_000).map(|i| (omega(50.0, 48_000) * i as f64).sin()).collect();
        let (mut out, mut on) = (Vec::new(), true);
        for at in (0..x.len()).step_by(block) {
            if moments.contains(&at) {
                on = !on;
                m.set_filters(on);
            }
            out.extend(run(&mut m, &[x[at..x.len().min(at + block)].to_vec()], 2, block).swap_remove(0));
        }
        out
    };
    let bend = |y: &[f64]| y[9000..].windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f64::max);
    let (still, once, back) = (bend(&go(&[], 48)), bend(&go(&[14_400], 48)), bend(&go(&[14_400, 14_544], 48)));
    println!("largest bend: steady {still:.2e}, off {once:.2e}, off and on again after 3 ms {back:.2e}");
    assert!(back < 1.1 * once);
    for block in [1, 16, 144] {
        assert!(go(&[14_400, 14_544], block) == go(&[14_400, 14_544], 48), "blocks of {block}");
    }
}

#[test]
fn whole_setups_do_not_depend_on_block_sizes() {
    let text = "options fir=linear prering=3ms\npipe in0 > lshelf f=100 g=4 > delay 0.31ms > out0\npipe in1 > riaa subsonic=yes > out1\ncrossfeed out0 out1 preset=3\nloudness out0 out1";
    let x = [Noise(1).vec(20_000), Noise(2).vec(20_000)];
    let go = |block| {
        let mut m = matrix(text, 44_100);
        let mut half = run(&mut m, &x, 2, block);
        m.set_filters(false);
        m.set_volume(-30.0);
        half.extend(run(&mut m, &x, 2, block));
        half
    };
    let whole = go(20_000);
    for block in [1, 100, 1023] {
        assert_eq!(go(block), whole, "blocks of {block}");
    }
}

#[test]
fn response_and_headroom_are_what_comes_out() {
    let text = "pipe in0 > peak f=1000 q=1 g=6 > out0\npipe in1 > gain 0.5 > out0";
    let designs = design(&setup(text), 48_000).unwrap();
    assert!((db(response(&designs, 48_000, 0, 0, 1000.0).norm()) - 6.0).abs() < 1e-3);
    // 6 dB and half of the other channel: 1.995 + 0.5
    assert!((peak_gain_db(&designs, 48_000, 2, 1)[0] - db(from_db(6.0) + 0.5)).abs() < 0.01);
    // A narrow peak is not missed, wherever it lies.
    for f in sweep(20.0, 19_000.0, 40) {
        let text = format!("pipe in0 > peak f={f} q=20 g=12 > peak f={} q=1 g=9 > out0", if f < 600.0 { 5000.0 } else { 50.0 });
        let designs = design(&setup(&text), 48_000).unwrap();
        let true_peak = sweep(0.98 * f, 1.02 * f, 2001).map(|f| db(response(&designs, 48_000, 0, 0, f).norm())).fold(f64::MIN, f64::max);
        assert!((peak_gain_db(&designs, 48_000, 1, 1)[0] - true_peak).abs() < 0.001, "{f}");
    }
}

/// Pipes that join with several delays make a comb whose teeth are finer than any fixed grid.
#[test]
fn the_highest_tooth_of_a_comb_is_found() {
    let text = "pipe in0 > out0\npipe in0 > delay 7.13ms > out0\npipe in0 > delay 11.37ms > out0\npipe -1*in0 > delay 29.9ms > out0";
    for (rate, fir) in [(44_100, ""), (96_000, ""), (44_100, "options fir=linear\npipe in0 > peak f=30 q=3 g=-1 > gain -60dB > out0\n")] {
        let d = design(&setup(&format!("{fir}{text}")), rate).unwrap();
        let found = peak_gain_db(&d, rate, 1, 1)[0];
        let line = (1..=100_000).map(|i| 0.5 * rate as f64 * i as f64 / 1e5).map(|f| db(response(&d[d.len() - 4..], rate, 0, 0, f).norm())).fold(f64::MIN, f64::max);
        println!("{rate} {}: found {found:.4} dB, on a fine line {line:.4} dB", fir.len());
        assert!((found - line).abs() < 0.03, "{found} {line}");
    }
}

/// The largest setup there can be starts at once.
#[test]
fn a_full_matrix_starts_quickly() {
    let text: String = (0..128).map(|i| format!("pipe in{i} > peak f=100 q=1 g=3 > hshelf f=5000 g=-2 > out{i}\n")).collect();
    let begun = std::time::Instant::now();
    let m = Matrix::new(&setup(&text), 44_100, 128, 128, 0.0).unwrap();
    println!("128 channels: {:.2} s", begun.elapsed().as_secs_f64());
    assert!((m.headroom().trim_db + 3.0).abs() < 0.1);
    assert!(begun.elapsed().as_secs() < 10, "paths that nothing uses must be left out of the search");
}

#[test]
fn speakers_are_aligned_and_levelled() {
    let s = setup("level out0 distance=250cm gain=-1.5dB\nlevel out1 distance=1.5m");
    let t = alignment(&s, 3);
    assert!(t[0] == 0.0 && (t[1] - 1.0 / 343.956).abs() < 1e-15 && t[2] == 0.0);
    for rate in [44_100, 705_600] {
        let mut stage = OutputStage::new(&s, rate, 2).unwrap();
        let n = 40_000;
        let tone: Vec<f64> = (0..n).map(|i| (omega(3000.0, rate) * i as f64).sin()).collect();
        let (mut a, mut b) = (tone.clone(), tone);
        stage.process(&mut [&mut a, &mut b]);
        let lag = |y: &[f64]| { // phase at 3 kHz over whole periods at the end
            let m = rate as usize / 300 * 10; // 3 kHz over whole periods
            dft(&y[n - m..], 0, omega(3000.0, rate))
        };
        let (a, b) = (lag(&a), lag(&b));
        let turn = (b * a.conj()).arg();
        let want = -std::f64::consts::TAU * 3000.0 / 343.956;
        println!("{rate}: {:.3} us off, level {:.4} dB", ((turn - want).sin() / (std::f64::consts::TAU * 3000.0)) * 1e6, db(a.norm() / b.norm()));
        assert!((turn - want).sin().abs() < std::f64::consts::TAU * 3000.0 * 1.6e-6);
        assert!((db(a.norm() / b.norm()) + 1.5).abs() < 0.05);
    }
    assert_eq!(dsd_alignment(&s, 2, 2_822_400).len(), 2);
}

#[test]
fn text_files_from_rew_and_autoeq() {
    let autoeq = "Preamp: -5.2 dB\nFilter 1: ON LSC Fc 90 Hz Gain 4.5 dB Q 0.70\nFilter 2: ON PK Fc 2500 Hz Gain 3.5 dB Q 1.50\nFilter 3: OFF PK Fc 300 Hz Gain -2.0 dB Q 0.60\nFilter 6: ON HSC Fc 10000 Hz Gain -4.2 dB Q 0.70";
    let f = eqfile::parse(autoeq).unwrap();
    assert_eq!((f.preamp_db, f.sections.len(), f.notes.len()), (-5.2, 3, 0));
    assert_eq!(f.sections[0].to_string(), "lshelf f=90 q=0.7 g=4.5");
    assert_eq!(f.sections[1].to_string(), "peak f=2500 q=1.5 g=3.5");
    let rew = "Filter Settings file\n\nRoom EQ V5.20\nDated: 07-Jan-2027 17:20:32\nEqualiser: Generic\nFilter  1: ON  PK       Fc   129.1 Hz  Gain -18.5 dB  Q  4.000\nFilter  2: ON  LPQ      Fc   10000 Hz  Q 0.4\nFilter  3: ON  HP       Fc    30,5 Hz\nFilter  4: ON  None\nFilter  5: ON  PEQ      Fc     100 Hz  Gain   1.0 dB  BW Oct 1.0\nFilter  6: ON  NO       Fc     50 Hz\nFilter  7: ON  Modal    Fc 100 Hz Gain 3.0 dB Q 5.41 T60 target 100 ms";
    let f = eqfile::parse(rew).unwrap();
    let text: Vec<String> = f.sections.iter().map(|s| s.to_string()).collect();
    assert_eq!(text[..3], ["peak f=129.1 q=4 g=-18.5", "lp f=10000 q=0.4", "hp f=30.5 q=0.7071067811865476"]);
    assert!(text[3] == "peak f=100 bw=1 g=1" && text[4] == "notch f=50 q=30" && text[5] == "peak f=100 q=5.41 g=3");
    assert_eq!(f.notes.len(), 1);
    let old = eqfile::parse("Equaliser: DSP1124P\nFilter 1: ON PA Fc 129.1Hz ( 125 +2 ) Gain -18.5dB BW/60 4.0").unwrap();
    assert!(old.sections[0].to_string().starts_with("peak f=129.1 bw=0.0666") && old.notes.len() == 1);
    for bad in ["", "Filter 1: ON PK Fc 100 Hz Gain 3 dB", "Filter 1: ON XX Fc 100 Hz Q 1", "Filter 1: ON PK Fc 2,500 Hz Gain 3 dB Q 1", "Filter 1: ON LS 6dB Fc 100 Hz Gain 3 dB", "Preamp: loud"] {
        assert!(eqfile::parse(bad).is_err(), "{bad}");
    }
}

/// Windows programs mark their files, some write two bytes per character.
#[test]
fn marked_and_wide_files_are_read() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("marked");
    std::fs::create_dir_all(&dir).unwrap();
    let eq = "Preamp: -5.2 dB\r\nFilter 1: ON LSC Fc 90 Hz Gain 4.5 dB Q 0.70\r\n";
    let wide = |swap: bool| format!("\u{feff}{eq}").encode_utf16().flat_map(|u| if swap { u.to_be_bytes() } else { u.to_le_bytes() }).collect::<Vec<u8>>();
    for (name, bytes) in [("utf8", eq.into()), ("marked", format!("\u{feff}{eq}").into_bytes()), ("le", wide(false)), ("be", wide(true))] {
        std::fs::write(dir.join(name), bytes).unwrap();
        assert_eq!(eqfile::read(&dir.join(name)).unwrap(), eqfile::parse(eq).unwrap(), "{name}");
    }
    std::fs::write(dir.join("setup"), "\u{feff}pipe in0 > gain -6dB > out0").unwrap();
    assert_eq!(Setup::read(&dir.join("setup")).unwrap().pipes.len(), 1);
}

/// A negative limit is none, as in the feature this follows.
#[test]
fn a_negative_limit_is_no_limit() {
    let plain = setup("options fir=linear");
    assert_eq!(setup("options fir=linear prering=-1ms"), plain);
    assert_eq!(setup("options fir=linear prering=-1ms strict=yes"), plain);
    assert_ne!(setup("options fir=linear prering=0ms"), plain);
}

#[test]
fn mistakes_are_named() {
    for (text, hint) in [
        ("pipe in0 > pek f=1 > out0", "pek"),
        ("\npipe in0 > peak f=1000 g=3 > out0", "line 2"),
        ("pipe in0 > peak f=1000 q=1 bw=1 g=3 > out0", "one of"),
        ("pipe in0 > peak f=1000 q=1 g=3 h=2 > out0", "\"h\""),
        ("pipe in0 > lp1 f=1000 q=1 > out0", "\"q\""),
        ("pipe in0 in1 > out0", "+ or -"),
        ("pipe in0 > out0 +", "missing"),
        ("pipe in0", "at least"),
        ("pipe in200 > out0", "in200"),
        ("pipe in0 > wav \"a b.wav > out0", "quotation"),
        ("options fir=minimum prering=1ms", "prering"),
        ("options fir=linear strict=yes", "limit"),
        ("options trim=loud", "peaks"),
        ("testtone", "level= is missing"),
        ("testtone level=0dB", "volume control"),
        ("testtone level=-30dB each=0s", "60 s"),
        ("loudness out0 from=-20 to=0", "full scale"),
        ("loudness out0 from=-60 to=3", "full scale"),
        ("loudness out0 from=-10 to=0 > peak f=1010 q=1000 g=12", "full scale"),
        ("loudness out0 out1 from=-20 to=0 > lshelf f=100 s=1 g=15\nloudness out1 from=-20 to=0 > lshelf f=100 s=1 g=15", "out1 has two loudness"),
        ("loudness out0 out0", "out0 has two loudness"),
        ("crossfeed out0", "two outputs"),
        ("crossfeed out0 out1 f=5", "300 to 2000"),
        ("loudness out0 from=-10 to=-20", "lower"),
        ("pipe in0 > delay 3 > out0", "unit"),
        ("tune out0", "tune"),
    ] {
        let e = Setup::parse(text, Path::new(".")).unwrap_err().to_string();
        assert!(e.contains(hint), "{text:?} says {e:?}");
    }
    let missing = setup("pipe in0 > wav \"nowhere.wav\" > out0");
    assert!(design(&missing, 48_000).unwrap_err().0.contains("nowhere.wav"));
    assert!(Matrix::new(&setup("pipe in5 > out0"), 48_000, 2, 2, 0.0).is_err());
}

#[test]
fn written_sections_read_back_the_same() {
    let text = "pipe in0 > lp f=80 q=0.5 > lp f=80 s=1.2 > lp1 f=90 > hp f=20 > hp1 f=10 > bp f=1kHz bw=1 > ap f=100 q=0.7 > notch f=50 q=10 > peak f=3000 q=2 g=-3dB phase=minimum > lshelf f=100 s=0.9 g=3 > hshelf f=9000 g=-2 > biquad b0=1 b1=0 b2=0 a0=1 a1=-0.5 a2=0 > out0";
    let first = setup(text);
    let again: Vec<String> = first.pipes[0].stages.iter().map(|s| match s { dsp_tone::setup::Stage::Eq(s) => s.to_string(), _ => String::new() }).collect();
    assert_eq!(setup(&format!("pipe in0 > {} > out0", again.join(" > "))), first);
}

#[test]
fn the_examples_in_the_docs_are_valid() {
    let text = include_str!("../../../../../docs/dsp/tone-setups.md");
    let examples: Vec<&str> = text.split("```setup\n").skip(1).map(|s| s.split("```").next().unwrap()).collect();
    assert_eq!(examples.len(), 6);
    for e in examples {
        Setup::parse(e, Path::new(".")).unwrap();
    }
    // The one that needs no files also runs.
    let third = text.split("```setup\n").nth(3).unwrap().split("```").next().unwrap();
    assert!(Matrix::new(&setup(third), 44_100, 2, 2, 0.0).unwrap().delay() > 0);
}

/// A pipe that is late on purpose has no common delay, but a volume guard must know how long it still holds the music.
#[test]
fn a_late_pipe_and_a_far_loudspeaker_say_how_long_they_hold_the_music() {
    let make = |text: &str| dsp_tone::matrix::Matrix::new(&Setup::parse(text, std::path::Path::new(".")).unwrap(), 48_000, 2, 2, 0.0).unwrap();
    let m = make("pipe in0 > out0\npipe in1 > delay 1s > out1");
    assert_eq!((m.delay(), m.holds()), (0, 48_000));
    let far = Setup::parse("pipe in0 > out0\npipe in1 > out1\nlevel out0 distance=1m\nlevel out1 distance=35.3m", std::path::Path::new(".")).unwrap();
    let o = dsp_tone::output::OutputStage::new(&far, 48_000, 2).unwrap();
    assert!((4_700..5_000).contains(&(o.holds() - o.delay())), "0.1 s of air: {}", o.holds());
}
