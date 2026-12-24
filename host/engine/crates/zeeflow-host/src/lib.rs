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
    dsp_edge_sinc::register(&mut r, &convolver);
    dsp_long_sinc::register(&mut r, &convolver);
    dsp_gauss::register(&mut r, &convolver);
    dsp_cascade::register(&mut r, &convolver);
    dsp_plateau::register(&mut r, &convolver);
    dsp_interpolate::register(&mut r, &convolver);
    dsp_dither::register(&mut r);
    dsp_level::register(&mut r);
    dsp_source_care::register(&mut r, &convolver);
    dsp_source_care::register_repairs(&mut r);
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

/// The way from the chosen filter's rate to the DSD rate.
pub fn set_dsd_step(r: &mut Registry, method: dsp_dsd_rate::Method) {
    r.set_dsd_step(Arc::new(move |source_hz, from_hz, dsd_hz, channels| {
        let steps = dsp_dsd_rate::steps(method, source_hz, from_hz, dsd_hz)?;
        let plan = dsp_convolver::Plan::new(&steps.iter().collect::<Vec<_>>(), &dsp_convolver::Options::default()).ok()?;
        Some((0..channels).map(|_| Box::new(plan.channel()) as Box<dyn Resampler>).collect())
    }));
}
