// SPDX-License-Identifier: MIT
//! What `Sender::new` answers with the linked library (tests/header.rs links one of another API version).

fn main() {
    println!("{:?}", engine_sender::Sender::new().err());
}
