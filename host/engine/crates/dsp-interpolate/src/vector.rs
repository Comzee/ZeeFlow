// SPDX-License-Identifier: MIT
//! The two inner loops, compiled twice: plain, and for processors with 256-bit vectors and fused multiply-add.

/// a * b + c
#[inline(always)]
fn madd<const FUSED: bool>(a: f64, b: f64, c: f64) -> f64 {
    if FUSED { a.mul_add(b, c) } else { a * b + c }
}

/// Declares `$name`, which runs `$body` in the best version for this processor.
macro_rules! twice {
    ($(#[$note:meta])* $name:ident, $wide:ident, $body:ident, ($($arg:ident: $ty:ty),*) $(-> $ret:ty)?) => {
        #[cfg(target_arch = "x86_64")]
        #[target_feature(enable = "avx2,fma")]
        $(#[$note])*
        fn $wide($($arg: $ty),*) $(-> $ret)? { $body::<true>($($arg),*) }

        #[inline]
        $(#[$note])*
        pub fn $name($($arg: $ty),*) $(-> $ret)? {
            #[cfg(target_arch = "x86_64")]
            if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
                // SAFETY: the two features were just found on this processor.
                return unsafe { $wide($($arg),*) };
            }
            $body::<{ cfg!(target_arch = "aarch64") }>($($arg),*)
        }
    };
}

const LANES: usize = 4;

// SOURCE: common | polyphase FIR (Crochiere and Rabiner, Multirate Digital Signal Processing)
/// Fixed-phase filtering: output i is the sum of `samples` from position p on times the row of taps for that phase,
/// where (p, phase) starts at (`first`, `phase`) and moves on by `down` / `up` samples each time.
#[inline(always)]
#[expect(clippy::too_many_arguments)]
fn rows_body<const FUSED: bool>(
    samples: &[f64], rows: &[f64], taps: usize, up: usize, down: usize, first: usize, phase: usize, out: &mut [f64],
) {
    let (jump, turn) = (down / up, down % up);
    let (mut at, mut phase) = (first, phase);
    for y in out {
        let row = &rows[phase * taps..][..taps];
        let window = &samples[at..][..taps];
        let mut sum = [[0.0; LANES]; 2];
        let (mut r, mut w) = (row.chunks_exact(2 * LANES), window.chunks_exact(2 * LANES));
        for (r, w) in (&mut r).zip(&mut w) {
            for i in 0..LANES {
                sum[0][i] = madd::<FUSED>(r[i], w[i], sum[0][i]);
                sum[1][i] = madd::<FUSED>(r[LANES + i], w[LANES + i], sum[1][i]);
            }
        }
        for (r, w) in r.remainder().chunks_exact(LANES).zip(w.remainder().chunks_exact(LANES)) {
            for i in 0..LANES {
                sum[0][i] = madd::<FUSED>(r[i], w[i], sum[0][i]);
            }
        }
        let s: [f64; LANES] = std::array::from_fn(|i| sum[0][i] + sum[1][i]);
        *y = (s[0] + s[2]) + (s[1] + s[3]);
        at += jump;
        phase += turn;
        if phase >= up {
            phase -= up;
            at += 1;
        }
    }
}
twice!(#[expect(clippy::too_many_arguments)] filter_rows, rows_avx2, rows_body,
    (samples: &[f64], rows: &[f64], taps: usize, up: usize, down: usize, first: usize, phase: usize, out: &mut [f64]));

// SOURCE: common | Horner's rule
/// One output of the moving-ratio stage: every tap is a polynomial in `v`. `piece` holds the constant terms of all
/// taps, then all linear terms, and so on; its degree is `piece.len() / window.len() - 1`, here always 5.
#[inline(always)]
fn poly_body<const FUSED: bool>(window: &[f64], piece: &[f64], v: f64) -> f64 {
    let n = window.len();
    let c: [&[f64]; 6] = std::array::from_fn(|d| &piece[d * n..][..n]);
    let mut sum = [0.0; LANES];
    for k in (0..n - n % LANES).step_by(LANES) {
        let row: [&[f64]; 6] = std::array::from_fn(|d| &c[d][k..k + LANES]);
        let x = &window[k..k + LANES];
        for i in 0..LANES {
            let mut tap = row[5][i];
            tap = madd::<FUSED>(tap, v, row[4][i]);
            tap = madd::<FUSED>(tap, v, row[3][i]);
            tap = madd::<FUSED>(tap, v, row[2][i]);
            tap = madd::<FUSED>(tap, v, row[1][i]);
            tap = madd::<FUSED>(tap, v, row[0][i]);
            sum[i] = madd::<FUSED>(tap, x[i], sum[i]);
        }
    }
    (sum[0] + sum[2]) + (sum[1] + sum[3])
}
twice!(filter_poly, poly_avx2, poly_body, (window: &[f64], piece: &[f64], v: f64) -> f64);
