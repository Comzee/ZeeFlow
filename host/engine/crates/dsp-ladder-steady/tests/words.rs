// SPDX-License-Identifier: MIT
use dsp_api::Quantiser;
use dsp_ladder_steady::Ladder;

/// Direct convolution and a search in physical levels, design/check.py.
#[test]
fn matches_the_decimal_reference() {
    let mut count = 0;
    for line in include_str!("words.txt").lines() {
        let columns: Vec<_> = line.split_whitespace().collect();
        let bits: u32 = columns[1].parse().unwrap();
        let mut q = Ladder::new(
            columns[0].parse().unwrap(), bits, columns[2].parse().unwrap(),
            columns[3].parse().unwrap(), columns[4].parse().unwrap(),
        ).unwrap();
        let x: Vec<_> = (0..1500).map(|i| {
            let v = (((i * 40503 + 12345) % 65536) - 32768) as f64 / 32768.0;
            match i {
                100..120 => 1.0,
                120..145 => -1.0,
                145..345 => 0.0,
                _ if i % 3 != 0 => v / (1u32 << (bits - 2)) as f64,
                _ => v,
            }
        }).collect();
        let mut y = [0; 1500];
        q.process(&x, &mut y);
        let signature = y.into_iter().fold(0u64, |sum,w| {
            sum.wrapping_mul(1099511628211).wrapping_add((w >> (32 - bits)) as u32 as u64)
        });
        assert_eq!(signature, columns[5].parse::<u64>().unwrap(), "{line}");
        count += 1;
    }
    assert_eq!(count, 30);
}
