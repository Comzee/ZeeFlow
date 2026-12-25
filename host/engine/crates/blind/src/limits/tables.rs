// SPDX-License-Identifier: MIT
//! Made by design/stopping_rules.py: do not edit. For each round, from the first: the lead (right minus wrong) from which it is "heard",
//! and the one down to which the test gives up. What they do is computed again in tests/rates.rs.

use super::{Limits, NEVER};

// SOURCE: own | the optimum of a linear program, design/stopping_rules.py
#[rustfmt::skip]
pub(super) const TABLES: &[Limits] = &[
    Limits { rounds: 16, preference: false,
        heard: &[3, 4, 5, 6, 7, 8, 7, 8, 7, 8, 9, 8, 9, 10, 9, 8],
        nothing: &[-NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, 0, 1, 2, 3, 4, -NEVER, 4, 5, 6] },
    Limits { rounds: 16, preference: true,
        heard: &[3, 4, 5, 6, 7, 8, 7, 8, 9, 8, 9, 10, 9, 10, 9, 8],
        nothing: &[-1, -1, -1, -1, -1, -1, -1, 2, 3, 4, 5, -1, 5, 6, 7, 6] },
    Limits { rounds: 25, preference: false,
        heard: &[3, 4, 5, 6, 7, 8, 7, 8, 7, 8, 9, 8, 9, 10, 9, 10, 11, 10, 11, 10, 11, 12, 11, 12, 9],
        nothing: &[-NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, 2, -NEVER, 2, -NEVER, 2, 3, -NEVER, 3, 4, -NEVER, 4, 5, 6, 7, 8, 7] },
    Limits { rounds: 25, preference: true,
        heard: &[3, 4, 5, 6, 7, 8, 9, 10, 9, 10, 11, 10, 11, 10, 11, 12, 11, 12, 13, 12, 13, 12, 13, 12, 11],
        nothing: &[-1, -1, -1, -1, -1, -1, -1, -1, -1, 0, 1, 2, -1, 2, 3, -1, 3, 4, -1, 4, 5, 6, 7, 8, 9] },
    Limits { rounds: 40, preference: false,
        heard: &[3, 4, 5, 6, 7, 8, 9, 8, 9, 10, 9, 10, 11, 10, 11, 10, 11, 12, 11, 12, 13, 12, 13, 12, 13, 14, 13, 14, 15, 14, 15, 14, 15, 14, 15, 14, 15, 14, 13, 12],
        nothing: &[-NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -2, -1, -NEVER, -1, 0, -NEVER, 0, 1, -NEVER, 1, 2, -NEVER, 2, -NEVER, 2, 3, -NEVER, 3, 4, -NEVER, 4, 5, 6, -NEVER, 6, 7, 8, 9, 10] },
    Limits { rounds: 40, preference: true,
        heard: &[3, 4, 5, 6, 7, 8, 9, 10, 11, 10, 11, 10, 11, 12, 11, 12, 13, 12, 13, 14, 13, 14, 13, 14, 15, 14, 15, 14, 15, 16, 15, 16, 15, 16, 15, 16, 15, 16, 15, 14],
        nothing: &[-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0, 1, -1, 1, -1, 1, 2, -1, 2, 3, -1, 3, 4, -1, 4, 5, -1, 5, 6, -1, 6, 7, 8, 9, 10, 11, 12] },
    Limits { rounds: 60, preference: false,
        heard: &[3, 4, 5, 6, 7, 8, 9, 10, 9, 10, 11, 10, 11, 12, 11, 12, 11, 12, 13, 12, 13, 14, 13, 14, 15, 14, 15, 14, 15, 16, 15, 16, 17, 16, 17, 16, 17, 18, 17, 18, 17, 18, 19, 18, 19, 18, 19, 18, 19, 18, 19, 18, 19, 18, 19, 18, 17, 16, 15, 14],
        nothing: &[-NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -NEVER, -3, -NEVER, -3, -2, -NEVER, -2, -NEVER, -2, -1, -NEVER, -1, 0, -NEVER, 0, -NEVER, 0, 1, -NEVER, 1, -NEVER, 1, 2, -NEVER, 2, -NEVER, 2, 3, -NEVER, 3, 4, -NEVER, 4, 5, -NEVER, 5, 6, -NEVER, 6, 7, -NEVER, 7, 8, 9, 10, 11, 12] },
    Limits { rounds: 60, preference: true,
        heard: &[3, 4, 5, 6, 7, 8, 9, 10, 11, 10, 11, 12, 11, 12, 11, 12, 13, 12, 13, 14, 13, 14, 15, 14, 15, 16, 15, 16, 15, 16, 17, 16, 17, 18, 17, 18, 19, 18, 19, 18, 19, 20, 19, 20, 19, 20, 19, 20, 21, 20, 21, 20, 21, 20, 21, 20, 19, 18, 17, 16],
        nothing: &[-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0, 1, -1, 1, -1, 1, 2, -1, 2, -1, 2, 3, -1, 3, -1, 3, 4, -1, 4, -1, 4, 5, -1, 5, 6, -1, 6, -1, 6, 7, -1, 7, 8, -1, 8, 9, -1, 9, 10, -1, 10, 11, 12, 13, 14] },
];
