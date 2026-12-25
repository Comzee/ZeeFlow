// SPDX-License-Identifier: MIT
//! The parts of the host program that can be tested by themselves: its config, its threads' places, its list of DSP parts
//! and what they cost here.

pub mod config;
pub mod measure;
pub mod place;

use dsp_api::{Kind, Registry, Resampler};
use dsp_api::registry::Convolver;
use std::sync::Arc;

/// Every DSP part this program has. **To add one**: depend on its crate in `Cargo.toml` and add its `register` here.
pub fn parts() -> Registry {
    let mut r = Registry::new();
    let convolver: Convolver = Arc::new(dsp_convolver::resamplers);
    dsp_basic::register(&mut r);
    dsp_short::register(&mut r, &convolver);
    dsp_classic_sinc::register(&mut r, &convolver);
    dsp_clear::register(&mut r, &convolver);
    dsp_taper::register(&mut r);
    dsp_human::register(&mut r);
    dsp_edge_sinc::register(&mut r, &convolver);
    dsp_long_sinc::register(&mut r, &convolver);
    dsp_gauss::register(&mut r, &convolver);
    dsp_cascade::register(&mut r, &convolver);
    dsp_plateau::register(&mut r, &convolver);
    dsp_interpolate::register(&mut r, &convolver);
    dsp_dither::register(&mut r);
    dsp_dither_follow::register(&mut r);
    dsp_ladder::register(&mut r);
    dsp_ladder_steady::register(&mut r);
    dsp_level::register(&mut r);
    dsp_loudness::register(&mut r);
    dsp_overs::register(&mut r);
    dsp_source_care::register(&mut r, &convolver);
    dsp_source_care::register_repairs(&mut r);
    dsp_tone::register_stages(&mut r);
    dsp_rebuild_peaks::register(&mut r);
    dsp_dsd_compensated::register(&mut r);
    dsp_dsd_follow::register(&mut r);
    dsp_dsd_words::register(&mut r);
    set_dsd_step(&mut r, dsp_dsd_rate::Method::SpreadComb);
    r
}

/// Adds the listener's tone setups, name and file, to `r`; a relative path counts from `folder`. Gives a line for each that says
/// what level it takes off.
pub fn add_tone(r: &mut Registry, setups: &[(String, String)], folder: &std::path::Path) -> Result<Vec<String>, String> {
    let paths: Vec<_> = setups.iter().map(|(name, file)| (name.as_str(), folder.join(file))).collect();
    dsp_tone::register(r, &paths.iter().map(|(n, p)| (*n, p.as_path())).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
    let line = |(name, _): &(&str, _)| format!("{name}: {}", r.about(Kind::Process, name).map_or("", |a| &a.summary));
    Ok(paths.iter().map(line).collect())
}

/// `--room FOLDER [settings]`: makes a tone setup from the measurements in the folder and writes it there with its report. Gives the
/// report and how the player gets to choose the setup. Nothing plays through it before the listener has put it into the config.
pub fn make_room(folder: &str, settings: &[String]) -> Result<String, String> {
    let made = dsp_room::correct_folder(std::path::Path::new(folder), settings).map_err(|e| e.0)?;
    let file = std::path::Path::new(folder).join("room.tone");
    let file = file.canonicalize().unwrap_or(file);
    Ok(format!("{}\nWritten: {}\nTo use it, put this into the config, and \"my-room\" into the output's `processes`, ahead of \"limiter-patient\":\n\n[tone]\nmy-room = {:?}\n", made.report, file.display(), file.display().to_string()))
}

/// `--room-sweep FILE [RATE]`: writes the test file to play and to record.
pub fn write_sweep(file: &str, rate: Option<&String>) -> Result<String, String> {
    let rate = match rate.map(|r| r.parse()) {
        None => 48_000,
        Some(Ok(r @ (44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000))) => r,
        Some(_) => return Err("the test file can have 44100, 48000, 88200, 96000, 176400 or 192000 Hz".into()),
    };
    std::fs::write(file, dsp_room::sweep::wav(rate)).map_err(|e| format!("{file}: {e}"))?;
    Ok(format!("Written: {file}, {rate} Hz, {:.0} s: a chirp, a sweep on the left, one on the right, a chirp.\nStart quietly. Play it with DSP off and record it at every place, in one go, as place-1.wav, place-2.wav and so on.", dsp_room::sweep::LENGTH_S))
}

/// The way from the chosen filter's rate to the DSD rate.
pub fn set_dsd_step(r: &mut Registry, method: dsp_dsd_rate::Method) {
    r.set_dsd_step(Arc::new(move |source_hz, from_hz, dsd_hz, channels| {
        let steps = dsp_dsd_rate::steps(method, source_hz, from_hz, dsd_hz)?;
        let plan = dsp_convolver::Plan::new(&steps.iter().collect::<Vec<_>>(), &dsp_convolver::Options::default()).ok()?;
        Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
    }));
}
