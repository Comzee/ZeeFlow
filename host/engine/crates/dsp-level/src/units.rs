// SPDX-License-Identifier: MIT
//! Decibels and gain factors.

/// 0 dB is a factor of exactly 1; minus infinity is 0.
pub fn db_to_gain(db: f64) -> f64 { 10f64.powf(db / 20.0) }

pub fn gain_to_db(gain: f64) -> f64 { 20.0 * gain.log10() }
