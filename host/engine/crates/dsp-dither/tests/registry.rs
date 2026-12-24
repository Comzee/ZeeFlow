// SPDX-License-Identifier: MIT
use dsp_api::{Group, Kind, Registry};
use dsp_dither::Mode;

#[test]
fn every_mode_is_listed_with_dithers_and_shapers_apart() {
    let mut registry = Registry::default();
    dsp_dither::register(&mut registry);
    let mut recommended = vec![];
    for mode in Mode::ALL {
        let about = registry.about(Kind::Quantiser, mode.name()).unwrap();
        let shaper = !dsp_dither::design::error_filter(mode, 705_600).is_empty();
        assert_eq!(about.group, if shaper { Group::Shaper } else { Group::Dither }, "{}", mode.name());
        assert!(about.ns_per_sample.is_some() && about.offers.as_ref().unwrap()(44_100, 705_600));
        if about.recommended { recommended.push(mode.name()); }
    }
    assert_eq!(recommended, ["triangular"]);
}
