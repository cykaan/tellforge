// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The "tell a game" page's translator: plain Turkish in, what was understood out, as JSON:
//! `{"base": map, "name": name, "summary": [lines], "notes": [what is done instead],
//! "unknown": [words not understood], "settings": {...}}`.

use wasm_bindgen::prelude::*;

/// A JSON string.
fn quoted(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// What a description of a game means, as JSON, said in Turkish.
#[wasm_bindgen]
pub fn describe(text: &str) -> String {
    describe_in(text, "tr")
}

/// What a description (in Turkish, English or Ukrainian, whichever it is) means, as JSON, said
/// in the page's language (`lang`: "tr", "en" or "uk"); "told_in" is the language it was written in.
#[wasm_bindgen]
pub fn describe_in(text: &str, lang: &str) -> String {
    use rr_play::lang::Lang;
    let say = Lang::of(lang).unwrap_or_default();
    let (plan, told) = rr_play::describe::describe_in(text, None);
    let list = |l: &[String]| l.iter().map(|l| quoted(l)).collect::<Vec<_>>().join(",");
    let notes: Vec<String> = plan
        .notes
        .iter()
        .map(|n| rr_play::describe::note_in(n, say))
        .collect();
    format!(
        "{{\"base\":{},\"name\":{},\"told_in\":{},\"summary\":[{}],\"notes\":[{}],\"unknown\":[{}],\"settings\":{}}}",
        quoted(plan.base.name()),
        quoted(&plan.name_in(say)),
        quoted(told.code()),
        list(&plan.summary_in(say)),
        list(&notes),
        list(&plan.unknown),
        plan.settings_in(say)
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn answers_in_json() {
        let j = super::describe("gece karlı harabede 5 taş topla");
        assert!(j.starts_with("{\"base\":\"harabe\",\"name\":\"Karlı gece taş avı\""));
        assert!(j.contains("\"Görev: 5 taş topla\""));
        let j = super::describe("zombiler ve uzaylılar, kaydet");
        assert!(j.contains("\"notes\":[\"Kaydetme") && j.contains("\"unknown\":[\"uzaylılar\"]"));
        assert!(j.contains("\"chasers\":8"));
        assert_eq!(super::quoted("a\"b\n"), "\"a\\\"b\\u000a\"");
        let j = super::describe_in("вночі збери 5 каменів", "en");
        assert!(
            j.contains("\"told_in\":\"uk\"") && j.contains("Goal: collect 5 gems"),
            "{j}"
        );
    }
}
