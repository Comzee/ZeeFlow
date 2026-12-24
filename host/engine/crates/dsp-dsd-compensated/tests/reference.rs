// SPDX-License-Identifier: MIT
//! The running code against the definition, written out plainly in doubled precision: every path keeps all its bits, all candidates are sorted, nothing is packed or traced back.

use dsp_dsd_compensated::{CATALOGUE, Tuning, by_name, delay, modulator};

/// A number as an unevaluated sum of two, some 32 digits. SOURCE: common | double-double arithmetic (Dekker 1971; Knuth, TAOCP vol. 2, 4.2.2)
#[derive(Clone, Copy)]
struct Wide(f64, f64);
impl Wide {
    fn sum(a: f64, b: f64) -> Wide { let s = a + b; let t = s - a; Wide(s, (a - (s - t)) + (b - t)) }
    fn add(self, o: Wide) -> Wide { let s = Wide::sum(self.0, o.0); let t = Wide::sum(self.1, o.1); let r = Wide::sum(s.0, s.1 + t.0); Wide::sum(r.0, r.1 + t.1) }
    fn mul(self, o: Wide) -> Wide { let p = self.0 * o.0; Wide::sum(p, self.0.mul_add(o.0, -p) + self.0 * o.1 + self.1 * o.0) }
    fn neg(self) -> Wide { Wide(-self.0, -self.1) }
}
fn wide(v: f64) -> Wide { Wide(v, 0.0) }

#[derive(Clone)]
struct Path { x: Vec<Wide>, cost: Wide, bits: Vec<bool> }

fn direct(t: &Tuning, paths: usize, seed: u64, input: &[f64]) -> Vec<bool> {
    let n = t.filter.order;
    let mut rng = seed;
    let mut alive = vec![Path { x: vec![wide(0.0); n], cost: wide(0.0), bits: vec![] }];
    for &sample in input {
        let u = 0.5 * sample;
        rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let dither = ((z ^ (z >> 31)) as i64) as f64 / 2f64.powi(63) * (t.dither + t.dither_slope * u * u);
        let v = wide(u).mul(wide(u));
        let mut c = wide(t.curve[3]);
        for k in (0..3).rev() { c = c.mul(v).add(wide(t.curve[k])); }
        let push = wide(u).add(c.mul(wide(u))).add(wide(dither));
        let mut next = vec![];
        for p in &alive {
            let q = p.x.iter().zip(&t.filter.weights).fold(push, |s, (x, a)| s.add(x.mul(wide(*a))));
            for y in [1.0, -1.0] {
                let e = wide(y).add(q.neg());
                next.push((p, y, p.cost.add(e.mul(e))));
            }
        }
        next.sort_by(|a, b| a.2 .0.total_cmp(&b.2 .0));
        let least = next[0].2;
        alive = next.iter().take(paths).map(|(p, y, cost)| {
            let mut x = p.x.clone();
            let mut feed = x[0];
            x[0] = x[0].add(wide(u)).add(wide(-y));
            for j in 0..n / 2 {
                let (i, next) = (2 * j + 1, x[2 * j + 2]);
                x[i] = x[i].add(feed).add(wide(t.filter.gains[j]).mul(next).neg());
                x[i + 1] = next.add(x[i]);
                feed = next;
            }
            let mut bits = p.bits.clone();
            bits.push(*y > 0.0);
            Path { x, cost: cost.add(least.neg()), bits }
        }).collect();
        // every 64 bits, of two among eight paths in practically the same state the dearer one is put out
        if paths == 8 && alive[0].bits.len() % 64 == 0 {
            for j in 1..alive.len() {
                for i in 0..j {
                    if alive[i].x.iter().zip(&alive[j].x).zip(&t.filter.weights).all(|((a, b), c)| ((a.0 - b.0) * c).abs() < 0.003) { alive[j].cost.0 += 1e9; }
                }
            }
        }
    }
    alive.swap_remove(0).bits
}

#[test]
fn running_code_agrees_with_the_definition_bit_for_bit() {
    const N: usize = 24 * 1024;
    let input: Vec<f64> = (0..N).map(|k| { let t = k as f64; 0.55 * (t * 6e-4).sin() + 0.45 * (t * 0.011).cos() }).collect();
    let plain = CATALOGUE.iter().filter(|s| !s.name.ends_with("deep")).map(|s| (s, 11_289_600));
    // the one whose paths meet in the same state often enough to be seen here
    for (s, hz) in plain.chain([(by_name("five-octet-deep").unwrap(), 45_158_400)]) {
        let t = s.tune(hz).unwrap();
        let mut m = modulator(&t, s.paths, 9);
        let late = delay(s.paths);
        let mut padded = input.clone();
        padded.resize(N + late, 0.0);
        let mut bytes = vec![0; padded.len() / 8];
        m.process(&padded, &mut bytes);
        // the direct search must see the same future as the running one
        let bits = direct(&t, s.paths, 9, &padded);
        let differ = (0..N).filter(|k| (bytes[(k + late) / 8] >> (7 - (k + late) % 8) & 1 == 1) != bits[*k]).count();
        assert_eq!(differ, 0, "{}: {differ} of {N} bits", s.name);
        assert_eq!(m.overloads(), 0);
    }
}
