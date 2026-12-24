// SPDX-License-Identifier: MIT
//! Every modulator against a second one, written separately in 40-digit arithmetic. The bits must be the same to the last one.
use dsp_dsd_words::CATALOGUE;

// SOURCE: own | design/reference.py writes reference.txt: name and bits in hexadecimal, for the input below and seed 1
#[test]
fn same_bits_as_the_calculation_with_40_digits() {
    const N: usize = 12_000;
    // a triangle, first to 0 dBFS, then almost to the ceiling, where the calmer loops come in
    let input: Vec<f64> = (0..N).map(|n| (1.0 - ((n % 4096) as f64 - 2048.0).abs() / 1024.0) * if n < N / 2 { 1.0 } else { 45.0 / 32.0 }).collect();
    let mut seen = 0;
    for line in include_str!("reference.txt").lines() {
        let (name, bits) = line.split_once(' ').unwrap();
        let mut m = CATALOGUE[seen].build(CATALOGUE[seen].rate as u32, 1).unwrap();
        assert_eq!(name, CATALOGUE[seen].name);
        let mut out = vec![0; N / 8];
        m.process(&input, &mut out);
        let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, bits, "{name}");
        assert_eq!(m.overloads(), 0);
        seen += 1;
    }
    assert_eq!(seen, CATALOGUE.len());
}
