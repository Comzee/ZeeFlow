// SPDX-License-Identifier: MIT
//! The hidden order: drawn once, before anything is heard, and sealed.

use crate::sha256::sha256_hex;
use std::io::{self, Read};

/// Fair coins.
pub trait Coins {
    fn flip(&mut self) -> io::Result<bool>;
}

/// The system's generator for keys and passwords.
pub struct SystemCoins {
    source: std::fs::File,
    bits: u8,
    left: u32,
}

impl SystemCoins {
    pub fn open() -> io::Result<SystemCoins> {
        Ok(SystemCoins { source: std::fs::File::open("/dev/urandom")?, bits: 0, left: 0 })
    }
}

impl Coins for SystemCoins {
    fn flip(&mut self) -> io::Result<bool> {
        if self.left == 0 {
            let mut byte = [0u8];
            self.source.read_exact(&mut byte)?;
            (self.bits, self.left) = (byte[0], 8);
        }
        self.left -= 1;
        Ok(self.bits >> self.left & 1 == 1)
    }
}

/// Which version hides behind X (or behind "1") in every round there can be: `true` is B. One fresh coin a round, so that no count of what
/// came before says anything about what comes next.
pub struct Key {
    pub(crate) control: Vec<Vec<bool>>,
    pub(crate) rounds: Vec<bool>,
    text: String,
    seal: String,
}

impl Key {
    /// `what`: the plan in words, which is sealed too.
    pub fn draw(what: &str, steps: usize, control_rounds: usize, rounds: usize, coins: &mut dyn Coins) -> io::Result<Key> {
        let mut row = |n: usize| (0..n).map(|_| coins.flip()).collect::<io::Result<Vec<bool>>>();
        // 128 bits that nobody knows, or a short order could be found by trying them all against the seal.
        let salt = row(128)?.chunks(4).map(|c| char::from_digit(c.iter().fold(0, |n, b| n * 2 + *b as u32), 16).unwrap_or('0')).collect::<String>();
        let control = (0..steps).map(|_| row(control_rounds)).collect::<io::Result<Vec<_>>>()?;
        let rounds = row(rounds)?;
        let letters = |row: &[bool]| row.iter().map(|b| if *b { 'B' } else { 'A' }).collect::<String>();
        let text = format!("{what}; check {}; rounds {}; salt {salt}", control.iter().map(|r| letters(r)).collect::<Vec<_>>().join(" "), letters(&rounds));
        Ok(Key { control, rounds, seal: sha256_hex(text.as_bytes()), text })
    }
    /// SHA-256 of [`Key::text`]: shown before the first round.
    pub fn seal(&self) -> &str {
        &self.seal
    }
    /// The order itself, for after the last round.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}
