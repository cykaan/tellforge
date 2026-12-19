// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! What the "anlat" page makes of each line: `cargo run --example anlat -- "cümle" ...`.
fn main() {
    for text in std::env::args().skip(1) {
        let (p, lang) = rr_play::describe::describe_in(&text, None);
        println!("== {text} [{lang:?}]");
        if lang != rr_play::lang::Lang::Tr {
            println!("   (türkçesi: {})", rr_play::lang::to_turkish(&text, lang));
        }
        for t in &p.things {
            println!(
                "   şey: {} {}{}",
                t.name,
                if t.zone { "(yer)" } else { "(eşya)" },
                if t.hidden { " gizli" } else { "" }
            );
        }
        for r in &p.rules {
            println!("   kural: {} => {}", r.when, r.then.join("; "));
        }
        if let Some(g) = p.goal {
            println!(
                "   görev: {} taş, süre {:?}, can {:?}, ulaş {}",
                g.collect, g.seconds, g.lives, g.reach
            );
        }
        if !p.unknown.is_empty() {
            println!("   ANLAŞILMADI: {}", p.unknown.join(", "));
        }
        for l in p.summary_in(lang) {
            println!("   özet: {l}");
        }
        for n in &p.notes {
            println!("   not: {n}");
        }
    }
}
