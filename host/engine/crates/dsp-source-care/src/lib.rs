// SPDX-License-Identifier: MIT
//! What a recording went through before it reached the player, and careful repairs. What to choose, with figures:
//! docs/dsp/source-care.md.
//!
//! * [`scan`]: everything about a track in one pass, and albums from their tracks.
//! * [`edge`]: the counter that says a file needs a filter that closes early.
//! * [`cleanup`]: thirteen low-passes at one rate. [`clean_edge`]: two upsampling filters that close before a converter's fault.
//! * [`clip`], [`declip`]: finds peaks that were cut off and rebuilds them; finds the mark of a limiter and gives back part.
//! * [`edge_repair`]: empties the top of the band, only where the counter fires.
//! * [`ahead`]: puts the repairs in front of the upsampling filter, where they belong.
//! * [`loudness`], [`truepeak`], [`meter`], [`band`]: the measuring parts by themselves.
//!
//! The parts that only measure have no way to change the music. Those that repair leave every sample they have no reason to
//! touch as it is, bit for bit, and all are off until the listener asks.

pub mod ahead;
pub mod band;
mod blocks;
pub mod clean_edge;
pub mod cleanup;
pub mod clip;
pub mod declip;
pub mod dsp;
pub mod edge;
pub mod edge_repair;
pub mod loudness;
pub mod meter;
pub mod scan;
pub mod truepeak;

pub use ahead::ahead;

use clean_edge::CleanEdge;
use cleanup::CleanupFilter;
use dsp_api::registry::Convolver;
use dsp_api::{About, Cost, Group, Kind, Process, Registry};
use dsp_convolver::Options;
use std::sync::Arc;

/// Puts the two clean-edge filters, run by `convolver`, and the thirteen clean-up filters into the registry. The clean-up
/// filters are processes: after the upsampling filter they do the same as before it, only at a higher rate.
pub fn register(registry: &mut Registry, convolver: &Convolver) {
    let texts = [
        (CleanEdge::round(), "Clean edge, round", "Closes before the edge of the band, where converters leave faults. Rings 0.7 ms; 0.1 dB less at 18.3 kHz with a CD."),
        (CleanEdge::tight(), "Clean edge, tight", "The same with more removed above 20 kHz and a little more treble kept. Rings 0.8 ms."),
    ];
    for (filter, title, summary) in texts {
        let name = dsp_api::FirDesign::name(&filter);
        registry.add_fir(Arc::new(filter), convolver.clone());
        registry.describe(Kind::Filter, name, About::new(title, summary, Cost::Low).group(Group::Gentle).offers(CleanEdge::offers).measured_ns(2.7));
    }
    register_cleanup(registry);
}

fn register_cleanup(registry: &mut Registry) {
    for filter in CleanupFilter::ALL {
        let make = move |s: &dsp_api::Setup| {
            // a fifth of a second at most until a sound comes out again
            let options = Options { max_block: Some((s.rate_hz as usize / 5).max(1024)), ..Options::default() };
            dsp_convolver::processes(&filter.fir(s.rate_hz)?, s.channels, &options)
        };
        registry.add_process(filter.name(), Arc::new(make));
        let (title, summary) = filter.text();
        let about = About::new(title, summary, Cost::Low).offers(move |_, hz| filter.offers(hz)).measured_ns(filter.ns_at_705_600_hz());
        registry.describe(Kind::Process, filter.name(), if filter == CleanupFilter::Edge20Linear { about.recommended() } else { about });
    }
}

/// The processes that must see the samples of the file, for a registry of their own: `declip`, `edge-repair` and the clean-up
/// filters. Use them with [`ahead()`], never at the output rate: after a filter no top is flat any more.
pub fn register_source(registry: &mut Registry) {
    fn each<P: Process + 'static>(n: usize, make: impl Fn() -> Option<P>) -> Option<Vec<Box<dyn Process>>> {
        (0..n).map(|_| make().map(|p| Box::new(p) as Box<dyn Process>)).collect()
    }
    registry.add_process("declip", Arc::new(|s| each(s.channels, || Some(declip::Declip::new(s.rate_hz)))));
    registry.describe(
        Kind::Process,
        "declip",
        About::new("Rebuild cut-off peaks", "For masters that were clipped. Peaks come back up to 6 dB over full scale: turn the volume down that much.", Cost::Low).measured_ns(70.0).recommended(),
    );
    registry.add_process("edge-repair", Arc::new(|s| each(s.channels, || edge_repair::EdgeRepair::new(s.rate_hz, s.rate_hz as f64 / 2.0))));
    registry.describe(
        Kind::Process,
        "edge-repair",
        About::new("Empty the top at sharp sounds", "Removes what a converter folded back, for some hundredths of a second each time, and the music above 19 kHz with it.", Cost::Low).measured_ns(22.0),
    );
    register_cleanup(registry);
}
