// SPDX-License-Identifier: MIT
//! Frames over a whole file with a known mask: study FILE_Y FILE_MASK FILE_OUT key=value ...
use dsp_rebuild_peaks::frame::{Knobs, Solver};
fn read(p: &str) -> Vec<f64> { std::fs::read(p).unwrap().chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect() }
fn cpu() -> f64 { std::fs::read_to_string("/proc/thread-self/schedstat").unwrap().split(' ').next().unwrap().parse::<f64>().unwrap() * 1e-9 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut k = Knobs::default();
    let mut init = 1.0f64;
    let (mut pw, mut out_pw) = (1.0f64, 2.0f64);
    for s in &a[4..] {
        let (n, v) = s.split_once('=').unwrap();
        let u = || v.parse::<usize>().unwrap();
        match n { "init" => init = v.parse().unwrap(), "pw" => pw = v.parse().unwrap(), "opw" => out_pw = v.parse().unwrap(), "frame" => k.frame = u(), "hop" => k.hop = u(), "rounds" => k.rounds = u(), "steps" => k.steps = u(), "smooth" => k.smooth = u(), "env" => k.envelope = v.parse().unwrap(), "floor" => k.floor = v.parse().unwrap(), "shrink" => k.shrink = v.parse().unwrap(), "rise" => k.rise = v.parse().unwrap(), "sweeps" => k.sweeps = u(), "work" => k.work = v.parse().unwrap(), "mean" => k.mean = u() == 1, _ => panic!("{n}") }
    }
    let (n, h) = (k.frame, k.hop);
    let pad = |v: Vec<f64>| { let mut z = vec![0.0; n]; z.extend(v); z.extend(vec![0.0; n + h]); z };
    let (y0, mask) = (read(&a[1]), read(&a[2]));
    let len = y0.len();
    let (y, mask) = (pad(y0), pad(mask));
    let w: Vec<f64> = (0..n).map(|i| (std::f64::consts::PI * i as f64 / n as f64).sin().powf(pw)).collect();
    let ow: Vec<f64> = (0..n).map(|i| (std::f64::consts::PI * i as f64 / n as f64).sin().powf(out_pw)).collect();
    let (mut out, mut norm) = (vec![0.0; y.len()], vec![0.0; y.len()]);
    let mut s = Solver::new(k);
    let t = cpu();
    // first guess: an arch between the slopes at both ends
    let mut arch = vec![0.0; y.len()];
    let mut i = 1;
    while i + 1 < y.len() {
        if mask[i] == 0.0 { i += 1; continue }
        let mut j = i;
        while j < y.len() - 1 && mask[j] != 0.0 { j += 1 }
        let (l, s) = (j - i, y[i].signum());
        let r = (l / 8).clamp(1, 32);
        let slope = |edge: usize, out: isize| { let q = (edge as isize + out * r as isize).clamp(0, y.len() as isize - 1) as usize; ((y[edge] - y[q]) * s / r as f64).max(0.0) };
        let g = 0.5 * (slope(i, -1) + slope(j - 1, 1));
        for q in i..j { let u = (q - i) as f64 + 0.5; arch[q] = (init * g * u * (l as f64 - u) / l as f64).min(y[q].abs()); }
        i = j;
    }
    let mut at = 0;
    while at + n <= y.len() {
        s.index.clear(); s.sign.clear(); s.low.clear(); s.value.clear();
        for i in 0..n { if mask[at + i] != 0.0 && w[i] > 1e-3 {
            let v = y[at + i];
            s.index.push(i); s.sign.push(v.signum()); s.low.push(v.abs() * w[i]);
            let g = if norm[at + i] > 0.0 { out[at + i] / norm[at + i] * v.signum() } else { v.abs() + arch[at + i] };
            s.value.push(g.max(v.abs()) * w[i]);
        } }
        if !s.index.is_empty() {
            let u: Vec<f64> = (0..n).map(|i| y[at + i] * w[i]).collect();
            s.solve(&u);
            for j in 0..s.index.len() { let i = s.index[j]; out[at + i] += s.sign[j] * s.value[j] / w[i] * ow[i]; norm[at + i] += ow[i]; }
        }
        at += h;
    }
    eprintln!("{:.3}", cpu() - t);
    let z: Vec<u8> = (n..n + len).flat_map(|i| (if norm[i] > 0.0 { out[i] / norm[i] } else { y[i] }).to_le_bytes()).collect();
    std::fs::write(&a[3], z).unwrap();
}
