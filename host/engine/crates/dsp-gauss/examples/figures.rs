// SPDX-License-Identifier: MIT
//! The measured figures of every filter, as the tables of docs/dsp/gauss.md. `figures [SOURCE_HZ OUTPUT_HZ]`

use dsp_api::FirDesign;
use dsp_fir_tools::measure::figures;
use dsp_gauss::FILTERS;

fn main() {
    let rates: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let (source, output) = if let [a, b] = rates[..] { (a, b) } else { (44_100, 705_600) };
    println!("{source} -> {output} Hz. Frequencies in kHz, ringing in ms above -60 / -100 / -140 dB\n");
    println!("| Name | -0.1 dB | -3 dB | -6 dB | -100 dB | At Nyquist, dB | Rings before | Rings after | Overshoot | Taps | Delay, ms |");
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for f in FILTERS {
        let Some(fir) = f.design(source, output) else { continue };
        let g = figures(&fir, source);
        let khz = g.edges.map(|e| format!("{:.2}", e / 1000.0));
        let ms = |r: [f64; 3]| r.map(|t| format!("{t:.2}")).join(" / ");
        // The highest value of the response to a step from 0 to 1.
        let up = fir.up as usize;
        let over = (0..up)
            .flat_map(|p| fir.taps[p..].iter().step_by(up).scan(0.0, |s, h| { *s += h; Some(*s) }))
            .fold(0.0, f64::max);
        println!(
            "| `{}` | {} | {} | {} | {} | {:.0} | {} | {} | {:.0} % | {} | {:.2} |",
            f.name, khz[0], khz[1], khz[2], khz[3], g.images, ms(g.before), ms(g.after), (over - 1.0) * 100.0, g.taps, g.delay_ms
        );
    }
}
