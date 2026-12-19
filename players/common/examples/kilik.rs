// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Writes the kımıltı model for a character told in words: `cargo run --example kilik -- "kırmızı şapkalı dev şövalye"`.
fn main() {
    let text = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    match rr_play::kilik::Look::from_text(&text) {
        Some(l) => print!("{}", l.kimilti()),
        None => eprintln!("nothing told that changes a character"),
    }
}
