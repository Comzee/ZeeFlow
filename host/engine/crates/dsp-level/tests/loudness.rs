// SPDX-License-Identifier: MIT
mod common;
use common::*;
use dsp_level::analysis::*;
use dsp_level::loudness::*;
use dsp_level::units::db_to_gain;
use std::f64::consts::FRAC_PI_4;

const RATE: u32 = 48_000;

fn analyse(rate: u32, weights: &[f64], channels: &[&[f64]]) -> Analysis {
    let mut a = Analyser::new(rate, weights);
    a.feed(channels);
    a.finish()
}

/// The curve printed for 48 kHz, at the frequency a filter for `rate` has it.
#[test]
fn loudness_of_a_tone_follows_the_printed_curve_at_every_rate() {
    let reading = |rate: u32, hz: f64| {
        let x = tone(rate as usize, hz, rate as f64, 0.25, 0.0);
        analyse(rate, &[1.0], &[&x]).loudness().unwrap()
    };
    for hz in [40.0, 100.0, 997.0, 2000.0, 9000.0, 18_000.0] {
        let printed = reading(48_000, hz);
        for rate in [44_100, 96_000, 384_000] {
            let here = reading(rate, hz);
            assert!((here - printed).abs() < 0.02, "{hz} Hz at {rate}: {here} for {printed}");
        }
    }
}

/// A stereo 1 kHz tone made of parts (seconds, dBFS).
fn parts(rate: u32, list: &[(f64, f64)]) -> Vec<f64> {
    list.iter().flat_map(|&(s, db)| tone((s * rate as f64) as usize, 1000.0, rate as f64, db_to_gain(db), 0.0)).collect()
}

#[test]
fn loudness_passes_the_ebu_tests_at_every_rate() {
    for rate in [44_100, 48_000, 96_000] {
        let cases: [(&[(f64, f64)], f64); 5] = [
            (&[(20.0, -23.0)], -23.0),
            (&[(20.0, -33.0)], -33.0),
            (&[(10.0, -36.0), (60.0, -23.0), (10.0, -36.0)], -23.0),
            (&[(10.0, -72.0), (10.0, -36.0), (60.0, -23.0), (10.0, -36.0), (10.0, -72.0)], -23.0),
            (&[(20.0, -26.0), (20.1, -20.0), (20.0, -26.0)], -23.0),
        ];
        // The long cases need no peak search, so they run at the lowest rate only.
        for (list, expected) in cases.iter().take(if rate == 44_100 { 5 } else { 2 }) {
            let x = parts(rate, list);
            let l = analyse(rate, STEREO, &[&x, &x]).loudness().unwrap();
            assert!((l - expected).abs() < 0.1, "{rate}: {l} for {expected}");
        }
    }
    let t = |db| tone(20 * RATE as usize, 1000.0, RATE as f64, db_to_gain(db), 0.0);
    let (front, centre, lfe, back) = (t(-28.0), t(-24.0), t(-3.0), t(-30.0));
    let l = analyse(RATE, FIVE_ONE, &[&front, &front, &centre, &lfe, &back, &back]).loudness().unwrap();
    assert!((l + 23.0).abs() < 0.1, "surround: {l}");
}

#[test]
fn true_peak_of_tones_that_hide_it() {
    let rate = RATE as f64;
    for (divisor, peak, phase) in [(4.0, 0.5, 0.0), (4.0, 0.5, 45.0), (6.0, 0.5, 60.0), (8.0, 0.5, 67.5), (4.0, 1.41, 45.0)] {
        let mut x = tone(24_000, rate / divisor, rate, peak, f64::to_radians(phase));
        for i in 0..480 { let g = i as f64 / 480.0; x[i] *= g; x[23_999 - i] *= g; }
        let a = analyse(RATE, &[1.0], &[&x]);
        assert!((a.true_peak / peak - 1.0).abs() < 0.0012, "fs/{divisor}: {} for {peak}", a.true_peak);
    }
}

#[test]
fn true_peak_of_random_music_like_sums_of_tones() {
    // Cosines up to 20 kHz that all line up at one instant between two samples, so the peak is known exactly.
    let mut r = Random(5);
    for _ in 0..40 {
        let at = 2000.0 + r.next();
        let mut x = vec![0.0; 4000];
        let mut exact = 0.0;
        for _ in 0..12 {
            let (hz, a) = (200.0 + 19_800.0 * r.next(), 0.2 * r.next());
            exact += a;
            for (i, x) in x.iter_mut().enumerate() { *x += a * (std::f64::consts::TAU * hz * (i as f64 - at) / 44_100.0).cos(); }
        }
        for i in 0..500 { let g = i as f64 / 500.0; x[i] *= g; x[3999 - i] *= g; }
        let found = analyse(44_100, &[1.0], &[&x]).true_peak;
        assert!((found / exact - 1.0).abs() < 0.0035, "{found} for {exact}");
    }
}

#[test]
fn an_album_is_its_tracks_end_to_end_and_block_sizes_do_not_matter() {
    let mut r = Random(4);
    let a: Vec<f64> = r.noise(44_100 * 2, 0.1);
    let b: Vec<f64> = r.noise(44_100 * 3, 0.9);
    let whole = [a.clone(), b.clone()].concat();
    let one = analyse(44_100, &[1.0], &[&whole]);
    let joined = Analysis::join([&analyse(44_100, &[1.0], &[&a]), &analyse(44_100, &[1.0], &[&b])]);
    // Each filter starts anew at a track, which is all the difference.
    assert!((one.loudness().unwrap() - joined.loudness().unwrap()).abs() < 1e-3);
    assert!((one.true_peak - joined.true_peak).abs() < 1e-12);

    let mut split = Analyser::new(44_100, &[1.0]);
    for piece in whole.chunks(777) { split.feed(&[piece]); }
    let split = split.finish();
    assert!((split.loudness().unwrap() - one.loudness().unwrap()).abs() < 1e-9);
    assert_eq!(split.true_peak, one.true_peak);
}

#[test]
fn a_scan_through_the_players_own_chain_sees_its_peaks() {
    /// Twice the rate and twice the level, by repeating samples.
    struct Doubler;
    impl dsp_api::Resampler for Doubler {
        fn process(&mut self, input: &[f64], output: &mut Vec<f64>) { output.extend(input.iter().flat_map(|x| [2.0 * x; 2])) }
        fn flush(&mut self, output: &mut Vec<f64>) { output.extend([0.0; 2]) }
        fn reset(&mut self) {}
        fn max_output(&self, input_len: usize) -> usize { 2 * input_len }
        fn delay(&self) -> f64 { 0.0 }
    }
    let mut a = Analyser::through(RATE, &[1.0], || Box::new(Doubler));
    a.feed(&[&[0.1, 0.7, -0.3]]);
    let a = a.finish();
    assert_eq!((a.sample_peak, a.true_peak >= 1.4, a.true_peak < 1.6), (0.7, true, true));
}

#[test]
fn silence_and_broken_samples() {
    assert_eq!(analyse(RATE, STEREO, &[&[0.0; 48_000], &[0.0; 48_000]]).loudness(), None);
    assert_eq!(analyse(RATE, STEREO, &[&[], &[]]).level(), Level { loudness_lufs: None, peak: None });
    let mut x = tone(48_000, 1000.0, 48_000.0, 0.5, FRAC_PI_4);
    let clean = analyse(RATE, &[1.0], &[&x]).loudness().unwrap();
    x[20_000] = f64::NAN;
    x[30_000] = f64::INFINITY;
    let a = analyse(RATE, &[1.0], &[&x]);
    assert!((a.loudness().unwrap() - clean).abs() < 0.1 && a.true_peak < 1.0);
}

#[test]
fn tags_in_all_their_spellings() {
    let read = |tags: &[(&str, &str)]| TrackLevel::from_tags(tags.iter().copied());
    let level = |l, p: Option<f64>| Some(Level { loudness_lufs: l, peak: p.map(Peak::Sample) });
    let t = read(&[("REPLAYGAIN_TRACK_GAIN", "-7.50 dB"), ("replaygain_track_peak", "1.000000"), ("ReplayGain_Album_Gain", " +2dB"), ("ARTIST", "-3 dB")]);
    assert_eq!(t, TrackLevel { track: level(Some(-10.5), Some(0.0)), album: level(Some(-20.0), None) });
    assert_eq!(read(&[("REPLAYGAIN_TRACK_GAIN", "007.25")]).track, level(Some(-25.25), None));
    assert_eq!(read(&[("REPLAYGAIN_TRACK_GAIN", "5.00 dB"), ("REPLAYGAIN_REFERENCE_LOUDNESS", "-23.00 LUFS")]).track, level(Some(-28.0), None));
    assert_eq!(read(&[("R128_TRACK_GAIN", "-573"), ("R128_ALBUM_GAIN", "+256")]), TrackLevel { track: level(Some(-23.0 + 573.0 / 256.0), None), album: level(Some(-24.0), None) });
    for bad in ["", "dB", "nan", "inf dB", "-7,5 dB", "9999 dB", "loud"] {
        assert_eq!(read(&[("REPLAYGAIN_TRACK_GAIN", bad), ("REPLAYGAIN_TRACK_PEAK", bad), ("R128_ALBUM_GAIN", bad)]), if bad == "" { TrackLevel::default() } else { read(&[("REPLAYGAIN_TRACK_PEAK", bad)]) });
    }
    assert_eq!(read(&[("REPLAYGAIN_TRACK_PEAK", "0.000000")]), TrackLevel::default());
}
