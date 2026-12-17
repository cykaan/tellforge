//! The "tell a game" page's translator: plain Turkish in, what was understood out, as JSON:
//! `{"base": map, "name": name, "summary": [lines], "settings": {...}}`.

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

/// What a description of a game means, as JSON.
#[wasm_bindgen]
pub fn describe(text: &str) -> String {
    let plan = rr_play::describe::describe(text);
    let lines: Vec<String> = plan.summary().iter().map(|l| quoted(l)).collect();
    format!(
        "{{\"base\":{},\"name\":{},\"summary\":[{}],\"settings\":{}}}",
        quoted(plan.base.name()),
        quoted(&plan.name()),
        lines.join(","),
        plan.settings()
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn answers_in_json() {
        let j = super::describe("gece karlı harabede 5 taş topla");
        assert!(j.starts_with("{\"base\":\"harabe\",\"name\":\"Karlı gece taş avı\""));
        assert!(j.contains("\"Görev: 5 taş topla\""));
        assert_eq!(super::quoted("a\"b\n"), "\"a\\\"b\\u000a\"");
    }
}
