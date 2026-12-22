// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Prints a figure's model as the factory gives it to kımıltı: `form file.kimilti`, or
//! `form --being penguen`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = match a.as_slice() {
        [f, n] if f == "--being" => rr_play::varlik::by_name(n)
            .expect("no such being")
            .kimilti(),
        [f] => std::fs::read_to_string(f).expect("no such file"),
        _ => panic!("form <file.kimilti> | --being <name>"),
    };
    print!("{}", rr_play::form::give(&text));
}
