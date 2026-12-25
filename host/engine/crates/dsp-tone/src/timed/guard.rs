// SPDX-License-Identifier: MIT
//! A sample peak safety net for both ears, independent of the user's volume.
//! Look ahead two 1 ms blocks. When playing block j, both ends of
//! its gain ramp are bounded by 1/peak(j). Both are also <= 1.
//! That covers every point on the ramp, including the very first.
// SOURCE: own | blocks of 1 ms, back with a time constant of 40 ms: 2 ms of delay in place of the 5 ms of a full limiter, at the price of a level that moves more
pub(super) struct Guard {
    blocks: [Vec<[f64; 2]>; 2],
    pos: usize,
    out: usize,
    next_peak: f64,
    incoming: f64,
    start: f64,
    end: f64,
    ramp: Vec<f64>,
}

impl Guard {
    pub(super) fn new(rate: u32) -> Self {
        let n = (rate as usize + 500) / 1000;
        let ramp = (0..n).map(|i| crate::ease(i as f64 / n as f64)).collect();
        Self { blocks: std::array::from_fn(|_| vec![[0.; 2]; n]), pos: 0, out: 0, next_peak: 1., incoming: 1., start: 1., end: 1., ramp }
    }
    pub(super) fn delay(&self) -> usize { 2 * self.ramp.len() }
    pub(super) fn reset(&mut self) {
        for b in &mut self.blocks { b.fill([0.; 2]); }
        self.pos = 0;
        self.out = 0;
        self.next_peak = 1.;
        self.incoming = 1.;
        self.start = 1.;
        self.end = 1.;
    }
    pub(super) fn push(&mut self, l: f64, r: f64) -> [f64; 2] {
        self.incoming = self.incoming.max(l.abs()).max(r.abs());
        let [a, b] = std::mem::replace(&mut self.blocks[self.out][self.pos], [l, r]);
        let gain = self.start + (self.end - self.start) * self.ramp[self.pos];
        self.pos += 1;
        if self.pos == self.ramp.len() {
            self.pos = 0;
            self.out ^= 1;
            self.start = self.end;
            // Recovery with a time constant of 40 ms. Only attenuation persists across a
            // volume jump. Return exactly to unity after recovery.
            let release = (self.start + 0.025 * (1. - self.start) + 0.00001).min(1.);
            self.end = release.min(1. / self.next_peak.max(self.incoming));
            self.next_peak = self.incoming;
            self.incoming = 1.;
        }
        [(gain * a).clamp(-1., 1.), (gain * b).clamp(-1., 1.)]
    }
}
