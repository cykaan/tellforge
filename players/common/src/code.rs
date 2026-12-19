// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The game's own code ("kod"): a small language for what one-line rules cannot say, with
//! numbers, text, lists, `if`, loops, functions of one's own and events.
//!
//! It is written after a line `kod` (`code`, `код`) at the end of the rules, and reads in
//! Turkish, English or Ukrainian:
//!
//! ```text
//! kod
//! altın = 0
//! fonk ödül(n) {
//!     eğer n > 3 { dön n * 10 } değilse { dön n }
//! }
//! olay aldı anahtar {
//!     altın += ödül(5)
//!     söyle("Altın: " + altın)
//!     eğer altın >= 50 { göster("kapı") }
//! }
//! ```
//!
//! - **Values:** numbers, text in quotes, `doğru` / `yanlış`, `yok`, lists `[1, 2, 3]`.
//!   A list's first item is `l[1]`; `l[-1]` is its last.
//! - **Statements:**
//!   - `x = …` and `+=`, `-=`, `*=`, `/=`;
//!   - `eğer … { } değilse eğer … { } değilse { }`;
//!   - `iken … { }` (while);
//!   - `her x içinde … { }` (for each, over a list or `aralık(1, 10)`);
//!   - `kır` (break), `devam` (continue), `dön …` (return).
//! - **Functions of one's own:** `fonk ad(a, b) { … }`. Names first given a value in a function
//!   are its own; the others are the game's.
//! - **Events:** `olay WHEN { … }`, where WHEN is anything a rule waits for: `aldı X`,
//!   `ulaştı X`, `her 5`, `puan >= 10`, `yakalandı`, … Each runs as the rule would, once or each
//!   time.
//! - **The rest:** what is outside functions and events runs once, when the game starts. The
//!   numbers the rules name (`puan`) are the same numbers in the code, both ways.
//! - **Later:** `sonra 2 { … }` runs the block 2 seconds later, with the names it had then
//!   (`bekle` is not in the code: it would stop everything).
//! - **The game's own** (from the [`Host`], see `script::GAME_CALLS`): saying, showing, winning;
//!   `ekran("Altın", altın)` puts a line on the screen; `tuş("e")` is whether a key is held,
//!   and `olay tuş e { … }` runs when it goes down; `konum("kutu")` and `konumum()` give places
//!   as `[x, y, z]`, `taşı("kutu", x, y, z)` moves a thing.
//! - **Libraries:** code kept to share between games. A game carries the ones it uses after its
//!   own code, each after a line `kütüphane NAME` (`library`, `бібліотека`). `kullan NAME`
//!   (`use`, `використати`) names one; its functions are then everyone's, and its mistakes say
//!   "kütüphane NAME satır N".
//! - **The lines run** (`tracing`): with the debug panel open, the last lines run are kept with
//!   the values given (`trace`), to follow the code step by step.
//! - **Safety:** a run doing too much (a loop that never ends) is stopped, as is a function
//!   calling itself too deep. An event that went wrong says so on the screen and does not run
//!   again.
//!
//! Keywords are in [`KEYWORDS`]; functions built in are in [`BUILT_IN`], and the game's own
//! (`söyle`, `göster`, `uzaklık`, …) come from the [`Host`].

/// A value in the code.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    None,
    Bool(bool),
    Num(f64),
    Text(String),
    List(Vec<Value>),
}

impl Value {
    fn truthy(&self) -> bool {
        match self {
            Value::None => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0,
            Value::Text(t) => !t.is_empty(),
            Value::List(l) => !l.is_empty(),
        }
    }

    /// As said on the screen: whole numbers without a point, others with at most three places.
    pub fn shown(&self) -> String {
        match self {
            Value::None => "yok".into(),
            Value::Bool(b) => if *b { "doğru" } else { "yanlış" }.into(),
            Value::Num(n) => num_text(*n),
            Value::Text(t) => t.clone(),
            Value::List(l) => format!(
                "[{}]",
                l.iter().map(Value::source).collect::<Vec<_>>().join(", ")
            ),
        }
    }

    /// As code, read back the same (how a saved game keeps it).
    pub fn source(&self) -> String {
        match self {
            Value::None => "yok".into(),
            Value::Bool(b) => if *b { "doğru" } else { "yanlış" }.into(),
            Value::Num(n) if n.is_finite() => format!("{n}"),
            Value::Num(_) => "0".into(),
            Value::Text(t) => format!(
                "\"{}\"",
                t.replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n")
            ),
            Value::List(l) => format!(
                "[{}]",
                l.iter().map(Value::source).collect::<Vec<_>>().join(", ")
            ),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Value::None => "yok",
            Value::Bool(_) => "doğru/yanlış",
            Value::Num(_) => "sayı",
            Value::Text(_) => "yazı",
            Value::List(_) => "liste",
        }
    }
}

fn num_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        let s = format!("{n:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// The game, as the code sees it: its numbers, and functions of its own (saying, showing,
/// distances).
pub trait Host {
    /// A number of the game's own (the rules'), if there is one by that name.
    fn get(&mut self, name: &str) -> Option<Value>;
    /// Sets a number of the game's own; false if there is none by that name.
    fn set(&mut self, name: &str, v: &Value) -> bool;
    /// A function of the game's (`name` as written); `None` if it has none by that name.
    fn call(&mut self, name: &str, args: &[Value]) -> Option<Result<Value, String>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kw {
    If,
    Else,
    While,
    For,
    In,
    Fn,
    Return,
    Break,
    Continue,
    And,
    Or,
    Not,
    True,
    False,
    Nothing,
    On,
    After,
    Use,
}

/// The words of the language, in Turkish, English and Ukrainian.
pub const KEYWORDS: &[(&str, &str)] = &[
    ("eğer", "if"),
    ("değilse", "else"),
    ("iken", "while"),
    ("her", "for"),
    ("içinde", "in"),
    ("fonk", "fn"),
    ("dön", "return"),
    ("kır", "break"),
    ("devam", "continue"),
    ("ve", "and"),
    ("veya", "or"),
    ("değil", "not"),
    ("doğru", "true"),
    ("yanlış", "false"),
    ("yok", "none"),
    ("olay", "on"),
    ("when", "on"),
    ("sonra", "after"),
    ("kullan", "use"),
    ("якщо", "if"),
    ("інакше", "else"),
    ("поки", "while"),
    ("для", "for"),
    ("в", "in"),
    ("функ", "fn"),
    ("повернути", "return"),
    ("перервати", "break"),
    ("продовжити", "continue"),
    ("і", "and"),
    ("або", "or"),
    ("не", "not"),
    ("так", "true"),
    ("ні", "false"),
    ("нічого", "none"),
    ("подія", "on"),
    ("коли", "on"),
    ("потім", "after"),
    ("використати", "use"),
];

fn keyword(w: &str) -> Option<Kw> {
    let w = KEYWORDS
        .iter()
        .find(|(k, _)| *k == w)
        .map_or(w, |(_, en)| *en);
    Some(match w {
        "if" => Kw::If,
        "else" => Kw::Else,
        "while" => Kw::While,
        "for" => Kw::For,
        "in" => Kw::In,
        "fn" => Kw::Fn,
        "return" => Kw::Return,
        "break" => Kw::Break,
        "continue" => Kw::Continue,
        "and" => Kw::And,
        "or" => Kw::Or,
        "not" => Kw::Not,
        "true" => Kw::True,
        "false" => Kw::False,
        "none" => Kw::Nothing,
        "on" => Kw::On,
        "after" => Kw::After,
        "use" => Kw::Use,
        _ => return None,
    })
}

/// Functions built into the language, by every name they go by (the first is the English one).
pub const BUILT_IN: &[&[&str]] = &[
    &["len", "uzunluk", "довжина"],
    &["range", "aralık", "діапазон"],
    &["push", "ekle", "додати"],
    &["remove", "çıkar", "прибрати"],
    &["text", "yazı", "текст"],
    &["number", "sayı", "число"],
    &["random", "rastgele", "випадково"],
    &["round", "yuvarla", "округлити"],
    &["floor", "aşağı", "вниз"],
    &["abs", "mutlak", "модуль"],
    &["sqrt", "karekök", "корінь"],
    &["min", "en_az", "мін"],
    &["max", "en_çok", "макс"],
    &["contains", "içerir", "містить"],
];

fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN
        .iter()
        .find(|names| names.contains(&name))
        .map(|names| names[0])
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Text(String),
    Name(String),
    Kw(Kw),
    /// What an event waits for, as written between `olay` and `{`.
    Event(String),
    Sym(&'static str),
    Line,
    /// The end of the code (and what is read past it).
    End,
}

const SYMS: &[&str] = &[
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "+", "-", "*", "/", "%", "<", ">", "=", "(",
    ")", "{", "}", "[", "]", ",", ";",
];

fn lex(src: &str, first_line: usize) -> Result<Vec<(Tok, usize)>, String> {
    let mut out = Vec::new();
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = first_line;
    let err = |line: usize, m: String| format!("kod satır {line}: {m}");
    while i < cs.len() {
        let c = cs[i];
        if c == '\n' {
            out.push((Tok::Line, line));
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '#' || (c == '/' && cs.get(i + 1) == Some(&'/')) {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
        } else if c.is_ascii_digit() {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            let t: String = cs[s..i].iter().collect();
            let n = t
                .parse()
                .map_err(|_| err(line, format!("bu bir sayı değil: {t}")))?;
            out.push((Tok::Num(n), line));
        } else if c == '"' || c == '\'' || c == '“' {
            let close = if c == '“' { '”' } else { c };
            i += 1;
            let mut t = String::new();
            loop {
                match cs.get(i) {
                    None | Some('\n') => {
                        return Err(err(line, "yazının sonunda tırnak yok".into()));
                    }
                    Some(&q) if q == close => break,
                    Some('\\') => {
                        i += 1;
                        t.push(match cs.get(i) {
                            Some('n') => '\n',
                            Some(&o) => o,
                            None => '\\',
                        });
                    }
                    Some(&o) => t.push(o),
                }
                i += 1;
            }
            i += 1;
            out.push((Tok::Text(t), line));
        } else if c.is_alphabetic() || c == '_' {
            let s = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[s..i].iter().collect();
            match keyword(&w) {
                Some(Kw::On) => {
                    // What the event waits for, up to its `{`, as a rule would have it.
                    let s = i;
                    while i < cs.len() && cs[i] != '{' && cs[i] != '\n' {
                        i += 1;
                    }
                    if cs.get(i) != Some(&'{') {
                        return Err(err(line, format!("{w}: sonra ne zaman, sonra {{")));
                    }
                    let what: String = cs[s..i].iter().collect();
                    out.push((Tok::Kw(Kw::On), line));
                    out.push((Tok::Event(what.trim().to_string()), line));
                }
                Some(k) => out.push((Tok::Kw(k), line)),
                None => out.push((Tok::Name(w), line)),
            }
        } else {
            let rest: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            let Some(s) = SYMS.iter().find(|s| rest.starts_with(**s)) else {
                return Err(err(line, format!("bu işaret bilinmiyor: {c}")));
            };
            out.push((Tok::Sym(s), line));
            i += s.chars().count();
        }
    }
    out.push((Tok::Line, line));
    out.push((Tok::End, line));
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Lit(Value),
    List(Vec<Expr>),
    Var(String),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Op(&'static str, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
enum Stmt {
    Expr(Expr),
    /// Name, the indexes after it (`l[1][2] = …`), the sign (`=`, `+=`, …), the value.
    Set(String, Vec<Expr>, &'static str, Expr),
    If(Vec<(Expr, Block)>, Option<Block>),
    While(Expr, Block),
    For(String, Expr, Block),
    Return(Option<Expr>),
    Break,
    Continue,
    /// `sonra N { … }`: the block, N seconds later.
    After(Expr, Block),
    /// `kullan araçlar`: this code uses that library (checked when read; nothing to do after).
    Use,
}

type Block = Vec<(Stmt, usize)>;

#[derive(Clone, Debug, PartialEq)]
struct Func {
    name: String,
    params: Vec<String>,
    body: Block,
}

/// The code of a game: its functions, events and what runs at the start, and where it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    funcs: Vec<Func>,
    /// What each event waits for (as a rule's "when"), and its line.
    pub events: Vec<(String, usize)>,
    bodies: Vec<Block>,
    top: Block,
    /// The code's own names given values outside functions (not the rules' numbers).
    pub globals: Vec<(String, Value)>,
    /// The start has run.
    pub started: bool,
    /// Events that went wrong once, not run again.
    broken: Vec<bool>,
    seed: u64,
    /// Blocks put off by `sonra`: seconds still to wait, the block, the names it had then.
    later: Vec<(f64, Block, Frame)>,
    /// The libraries it has with it, by name (see `library_head`).
    pub libs: Vec<String>,
    /// Keep the lines run (`trace`), for the debug panel.
    pub tracing: bool,
    /// The last lines run, with the names given values.
    pub trace: Vec<String>,
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    at: usize,
    /// The libraries named by `kullan`, with their lines.
    uses: Vec<(String, usize)>,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.at.min(self.toks.len() - 1)].0
    }
    fn line(&self) -> usize {
        self.toks[self.at.min(self.toks.len() - 1)].1
    }
    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.at += 1;
        t
    }
    fn err<T>(&self, m: impl Into<String>) -> Result<T, String> {
        Err(format!("kod satır {}: {}", self.line(), m.into()))
    }
    fn is(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sym(x) if *x == s)
    }
    fn eat(&mut self, s: &str) -> bool {
        let y = self.is(s);
        if y {
            self.at += 1;
        }
        y
    }
    fn expect(&mut self, s: &str) -> Result<(), String> {
        if self.eat(s) {
            Ok(())
        } else {
            self.err(format!("burada {s} olmalı"))
        }
    }
    fn skip_lines(&mut self) {
        while matches!(self.peek(), Tok::Line) || self.is(";") {
            self.at += 1;
        }
    }
    fn done(&self) -> bool {
        matches!(self.peek(), Tok::End)
    }
    fn name(&mut self) -> Result<String, String> {
        match self.next() {
            Tok::Name(n) => Ok(n),
            _ => {
                self.at -= 1;
                self.err("burada bir ad olmalı")
            }
        }
    }

    fn block(&mut self) -> Result<Block, String> {
        self.skip_lines();
        self.expect("{")?;
        let mut out = Vec::new();
        loop {
            self.skip_lines();
            if self.eat("}") {
                return Ok(out);
            }
            if self.done() {
                return self.err("} eksik");
            }
            let line = self.line();
            out.push((self.stmt()?, line));
        }
    }

    fn stmt(&mut self) -> Result<Stmt, String> {
        match self.peek().clone() {
            Tok::Kw(Kw::If) => {
                self.at += 1;
                let mut arms = vec![(self.expr()?, self.block()?)];
                let mut other = None;
                loop {
                    let back = self.at;
                    self.skip_lines();
                    if !matches!(self.peek(), Tok::Kw(Kw::Else)) {
                        self.at = back;
                        break;
                    }
                    self.at += 1;
                    if matches!(self.peek(), Tok::Kw(Kw::If)) {
                        self.at += 1;
                        arms.push((self.expr()?, self.block()?));
                    } else {
                        other = Some(self.block()?);
                        break;
                    }
                }
                Ok(Stmt::If(arms, other))
            }
            Tok::Kw(Kw::While) => {
                self.at += 1;
                Ok(Stmt::While(self.expr()?, self.block()?))
            }
            Tok::Kw(Kw::For) => {
                self.at += 1;
                let n = self.name()?;
                if !matches!(self.next(), Tok::Kw(Kw::In)) {
                    self.at -= 1;
                    return self.err("her X içinde …");
                }
                Ok(Stmt::For(n, self.expr()?, self.block()?))
            }
            Tok::Kw(Kw::Return) => {
                self.at += 1;
                if matches!(self.peek(), Tok::Line) || self.is(";") || self.is("}") {
                    Ok(Stmt::Return(None))
                } else {
                    Ok(Stmt::Return(Some(self.expr()?)))
                }
            }
            Tok::Kw(Kw::Break) => {
                self.at += 1;
                Ok(Stmt::Break)
            }
            Tok::Kw(Kw::After) => {
                self.at += 1;
                Ok(Stmt::After(self.expr()?, self.block()?))
            }
            Tok::Kw(Kw::Use) => {
                self.at += 1;
                let line = self.line();
                let n = match self.next() {
                    Tok::Name(n) | Tok::Text(n) => n,
                    _ => return self.err("kullan: hangi kütüphane?"),
                };
                self.uses.push((n, line));
                Ok(Stmt::Use)
            }
            Tok::Kw(Kw::Continue) => {
                self.at += 1;
                Ok(Stmt::Continue)
            }
            Tok::Kw(Kw::Fn | Kw::On) => self.err("fonk ve olay yalnızca en dışta olur"),
            _ => {
                let e = self.expr()?;
                for s in ["=", "+=", "-=", "*=", "/="] {
                    if self.eat(s) {
                        let mut idx = Vec::new();
                        let mut t = e;
                        while let Expr::Index(a, i) = t {
                            idx.push(*i);
                            t = *a;
                        }
                        idx.reverse();
                        let Expr::Var(n) = t else {
                            return self.err("yalnızca bir ada değer verilir");
                        };
                        return Ok(Stmt::Set(n, idx, s, self.expr()?));
                    }
                }
                Ok(Stmt::Expr(e))
            }
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut a = self.and()?;
        while matches!(self.peek(), Tok::Kw(Kw::Or)) {
            self.at += 1;
            a = Expr::Or(Box::new(a), Box::new(self.and()?));
        }
        Ok(a)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut a = self.not()?;
        while matches!(self.peek(), Tok::Kw(Kw::And)) {
            self.at += 1;
            a = Expr::And(Box::new(a), Box::new(self.not()?));
        }
        Ok(a)
    }
    fn not(&mut self) -> Result<Expr, String> {
        if matches!(self.peek(), Tok::Kw(Kw::Not)) {
            self.at += 1;
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        let a = self.sum()?;
        for s in ["==", "!=", "<=", ">=", "<", ">"] {
            if self.eat(s) {
                return Ok(Expr::Op(s, Box::new(a), Box::new(self.sum()?)));
            }
        }
        Ok(a)
    }
    fn sum(&mut self) -> Result<Expr, String> {
        let mut a = self.product()?;
        loop {
            let Some(s) = ["+", "-"].into_iter().find(|s| self.is(s)) else {
                return Ok(a);
            };
            self.at += 1;
            a = Expr::Op(s, Box::new(a), Box::new(self.product()?));
        }
    }
    fn product(&mut self) -> Result<Expr, String> {
        let mut a = self.unary()?;
        loop {
            let Some(s) = ["*", "/", "%"].into_iter().find(|s| self.is(s)) else {
                return Ok(a);
            };
            self.at += 1;
            a = Expr::Op(s, Box::new(a), Box::new(self.unary()?));
        }
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        let mut a = self.primary()?;
        while self.eat("[") {
            let i = self.expr()?;
            self.expect("]")?;
            a = Expr::Index(Box::new(a), Box::new(i));
        }
        Ok(a)
    }
    fn list(&mut self, close: &str) -> Result<Vec<Expr>, String> {
        let mut out = Vec::new();
        loop {
            while matches!(self.peek(), Tok::Line) {
                self.at += 1;
            }
            if self.eat(close) {
                return Ok(out);
            }
            out.push(self.expr()?);
            // A missing close is said where the line ended, not where the next one starts.
            let (back, line) = (self.at, self.line());
            while matches!(self.peek(), Tok::Line) {
                self.at += 1;
            }
            if !self.eat(",") {
                if !self.eat(close) {
                    self.at = back;
                    return Err(format!("kod satır {line}: burada {close} olmalı"));
                }
                return Ok(out);
            }
        }
    }
    fn primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Tok::Num(n) => Ok(Expr::Lit(Value::Num(n))),
            Tok::Text(t) => Ok(Expr::Lit(Value::Text(t))),
            Tok::Kw(Kw::True) => Ok(Expr::Lit(Value::Bool(true))),
            Tok::Kw(Kw::False) => Ok(Expr::Lit(Value::Bool(false))),
            Tok::Kw(Kw::Nothing) => Ok(Expr::Lit(Value::None)),
            Tok::Sym("(") => {
                let e = self.expr()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Sym("[") => Ok(Expr::List(self.list("]")?)),
            Tok::Name(n) => {
                if self.eat("(") {
                    Ok(Expr::Call(n, self.list(")")?))
                } else {
                    Ok(Expr::Var(n))
                }
            }
            Tok::Line => {
                self.at -= 1;
                self.err("satır bitti, bir değer olmalıydı")
            }
            _ => {
                self.at -= 1;
                self.err("burada bir değer olmalı")
            }
        }
    }
}

/// How much one run may do (statements and loop turns) before it is stopped.
pub const BUDGET: u32 = 200_000;
/// How deep functions may call functions.
pub const DEPTH: u32 = 60;
/// How many `sonra` blocks may wait at once.
pub const LATER: usize = 500;
/// How many of the last lines run the debug panel shows.
pub const TRACE: usize = 40;
/// Libraries' lines are counted from this many times their number (1, 2, …), apart from the
/// code's own.
const LIB: usize = 100_000;

/// The line names of libraries start with (`kütüphane araçlar`, `library tools`).
pub fn library_head(line: &str) -> Option<&str> {
    let mut w = line.split_whitespace();
    match (w.next(), w.next(), w.next()) {
        (Some("kütüphane" | "library" | "бібліотека"), Some(n), None) => Some(n),
        _ => None,
    }
}

/// Line `n` as said to people: in the code, or in a library.
fn where_line(n: usize, libs: &[String]) -> String {
    match (n / LIB).checked_sub(1).and_then(|k| libs.get(k)) {
        Some(lib) => format!("kütüphane {lib} satır {}", n % LIB),
        None => format!("kod satır {n}"),
    }
}

/// The same, short, for the debug panel's list of lines run.
fn short(n: usize, libs: &[String]) -> String {
    match (n / LIB).checked_sub(1).and_then(|k| libs.get(k)) {
        Some(lib) => format!("{lib} {}", n % LIB),
        None => format!("satır {n}"),
    }
}

/// What went wrong, with a library's line said as such ("kod satır 100003" → "kütüphane araçlar
/// satır 3").
fn relabel(e: String, libs: &[String]) -> String {
    let Some(rest) = e.strip_prefix("kod satır ") else {
        return e;
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    match digits.parse::<usize>() {
        Ok(n) if n >= LIB => format!("{}{}", where_line(n, libs), &rest[digits.len()..]),
        _ => e,
    }
}

enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

struct Run<'a> {
    funcs: &'a [Func],
    /// The lines run, with the names given values, when the debug panel is open.
    trace: Option<&'a mut Vec<String>>,
    libs: &'a [String],
    later: &'a mut Vec<(f64, Block, Frame)>,
    globals: &'a mut Vec<(String, Value)>,
    host: &'a mut dyn Host,
    seed: &'a mut u64,
    budget: u32,
    depth: u32,
    line: usize,
}

type Frame = Option<Vec<(String, Value)>>;

impl Run<'_> {
    fn err<T>(&self, m: impl Into<String>) -> Result<T, String> {
        Err(format!("kod satır {}: {}", self.line, m.into()))
    }

    fn tick(&mut self) -> Result<(), String> {
        if self.budget == 0 {
            return self.err("çok uzun sürdü (bitmeyen bir döngü mü?)");
        }
        self.budget -= 1;
        Ok(())
    }

    fn get(&mut self, frame: &Frame, n: &str) -> Result<Value, String> {
        if let Some(v) = frame.as_ref().and_then(|f| f.iter().find(|x| x.0 == n)) {
            return Ok(v.1.clone());
        }
        if let Some(v) = self.globals.iter().find(|x| x.0 == n) {
            return Ok(v.1.clone());
        }
        match self.host.get(n) {
            Some(v) => Ok(v),
            None => self.err(format!("{n} diye bir şey yok")),
        }
    }

    fn put(&mut self, frame: &mut Frame, n: &str, v: Value) -> Result<(), String> {
        if let Some(x) = frame.as_mut().and_then(|f| f.iter_mut().find(|x| x.0 == n)) {
            x.1 = v;
            return Ok(());
        }
        if let Some(x) = self.globals.iter_mut().find(|x| x.0 == n) {
            x.1 = v;
            return Ok(());
        }
        if self.host.get(n).is_some() {
            if !self.host.set(n, &v) {
                return self.err(format!("{n} bir sayı olmalı"));
            }
            return Ok(());
        }
        match frame {
            Some(f) => f.push((n.to_string(), v)),
            None => self.globals.push((n.to_string(), v)),
        }
        Ok(())
    }

    fn note(&mut self, what: String) {
        if let Some(t) = &mut self.trace {
            t.push(what);
            if t.len() > TRACE {
                t.remove(0);
            }
        }
    }

    fn block(&mut self, b: &Block, frame: &mut Frame) -> Result<Flow, String> {
        for (s, line) in b {
            self.line = *line;
            self.tick()?;
            if self.trace.is_some() && !matches!(s, Stmt::Set(..)) {
                let at = short(*line, self.libs);
                self.note(at);
            }
            match self.stmt(s, frame)? {
                Flow::Next => {}
                f => return Ok(f),
            }
        }
        Ok(Flow::Next)
    }

    fn stmt(&mut self, s: &Stmt, frame: &mut Frame) -> Result<Flow, String> {
        match s {
            Stmt::Expr(e) => {
                self.eval(e, frame)?;
            }
            Stmt::Set(n, idx, sign, e) => {
                let v = self.eval(e, frame)?;
                let v = if *sign == "=" {
                    v
                } else {
                    let old = self.get(frame, n)?;
                    let old = self.indexed(old, idx, frame)?;
                    self.op(&sign[..1], old, v)?
                };
                let v = if idx.is_empty() {
                    v
                } else {
                    let whole = self.get(frame, n)?;
                    let at = idx
                        .iter()
                        .map(|i| self.eval(i, frame))
                        .collect::<Result<Vec<_>, _>>()?;
                    self.replace(whole, &at, v)?
                };
                if self.trace.is_some() {
                    let at = short(self.line, self.libs);
                    self.note(format!("{at}: {n} = {}", v.source()));
                }
                self.put(frame, n, v)?;
            }
            Stmt::If(arms, other) => {
                for (c, b) in arms {
                    if self.eval(c, frame)?.truthy() {
                        return self.block(b, frame);
                    }
                }
                if let Some(b) = other {
                    return self.block(b, frame);
                }
            }
            Stmt::While(c, b) => {
                while self.eval(c, frame)?.truthy() {
                    self.tick()?;
                    match self.block(b, frame)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            Stmt::For(n, e, b) => {
                let items = match self.eval(e, frame)? {
                    Value::List(l) => l,
                    Value::Text(t) => t.chars().map(|c| Value::Text(c.to_string())).collect(),
                    Value::Num(k) => (1..=k.max(0.0) as i64)
                        .map(|i| Value::Num(i as f64))
                        .collect(),
                    v => return self.err(format!("{} üzerinde dönülmez", v.kind())),
                };
                let at = self.line;
                for it in items {
                    self.tick()?;
                    if self.trace.is_some() {
                        let where_ = short(at, self.libs);
                        self.note(format!("{where_}: {n} = {}", it.source()));
                    }
                    self.put(frame, n, it)?;
                    match self.block(b, frame)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            Stmt::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e, frame)?,
                    None => Value::None,
                };
                return Ok(Flow::Return(v));
            }
            Stmt::Break => return Ok(Flow::Break),
            Stmt::Continue => return Ok(Flow::Continue),
            Stmt::Use => {}
            Stmt::After(e, b) => {
                let Value::Num(t) = self.eval(e, frame)? else {
                    return self.err("sonra: kaç saniye sonra?");
                };
                if self.later.len() >= LATER {
                    return self.err(format!("sonra: en çok {LATER} iş bekleyebilir"));
                }
                self.later.push((t.max(0.0), b.clone(), frame.clone()));
            }
        }
        Ok(Flow::Next)
    }

    /// The place `i` in a list or text of `n` (1 is the first, -1 the last).
    fn place(&self, i: &Value, n: usize) -> Result<usize, String> {
        let Value::Num(k) = i else {
            return self.err("sıra bir sayı olmalı");
        };
        let k = *k as i64;
        let at = if k < 0 { n as i64 + k } else { k - 1 };
        if k == 0 || at < 0 || at >= n as i64 {
            return self.err(format!("{k}. yok (uzunluk {n})"));
        }
        Ok(at as usize)
    }

    fn indexed(&mut self, mut v: Value, idx: &[Expr], frame: &mut Frame) -> Result<Value, String> {
        for i in idx {
            let i = self.eval(i, frame)?;
            v = self.index(v, &i)?;
        }
        Ok(v)
    }

    fn index(&self, v: Value, i: &Value) -> Result<Value, String> {
        match v {
            Value::List(l) => {
                let at = self.place(i, l.len())?;
                Ok(l[at].clone())
            }
            Value::Text(t) => {
                let cs: Vec<char> = t.chars().collect();
                let at = self.place(i, cs.len())?;
                Ok(Value::Text(cs[at].to_string()))
            }
            v => self.err(format!("{} içinde sıra yok", v.kind())),
        }
    }

    fn replace(&self, whole: Value, at: &[Value], v: Value) -> Result<Value, String> {
        let Some((first, rest)) = at.split_first() else {
            return Ok(v);
        };
        let Value::List(mut l) = whole else {
            return self.err("yalnızca listenin bir yeri değişir");
        };
        let k = self.place(first, l.len())?;
        let inner = std::mem::take(&mut l[k]);
        l[k] = self.replace(inner, rest, v)?;
        Ok(Value::List(l))
    }

    fn op(&self, s: &str, a: Value, b: Value) -> Result<Value, String> {
        use Value::{Bool, List, Num, Text};
        Ok(match (s, a, b) {
            ("==", a, b) => Bool(a == b),
            ("!=", a, b) => Bool(a != b),
            ("+", Num(a), Num(b)) => Num(a + b),
            ("+", List(mut a), List(b)) => {
                a.extend(b);
                List(a)
            }
            ("+", Text(a), b) => Text(a + &b.shown()),
            ("+", a, Text(b)) => Text(a.shown() + &b),
            ("-", Num(a), Num(b)) => Num(a - b),
            ("*", Num(a), Num(b)) => Num(a * b),
            ("*", Text(a), Num(b)) => Text(a.repeat(b.clamp(0.0, 1000.0) as usize)),
            ("/", Num(_), Num(0.0)) => return self.err("sıfıra bölünmez"),
            ("/", Num(a), Num(b)) => Num(a / b),
            ("%", Num(_), Num(0.0)) => return self.err("sıfıra bölünmez"),
            ("%", Num(a), Num(b)) => Num(a.rem_euclid(b)),
            ("<", Num(a), Num(b)) => Bool(a < b),
            (">", Num(a), Num(b)) => Bool(a > b),
            ("<=", Num(a), Num(b)) => Bool(a <= b),
            (">=", Num(a), Num(b)) => Bool(a >= b),
            ("<", Text(a), Text(b)) => Bool(a < b),
            (">", Text(a), Text(b)) => Bool(a > b),
            ("<=", Text(a), Text(b)) => Bool(a <= b),
            (">=", Text(a), Text(b)) => Bool(a >= b),
            (s, a, b) => {
                return self.err(format!("{} {s} {} olmaz", a.kind(), b.kind()));
            }
        })
    }

    fn eval(&mut self, e: &Expr, frame: &mut Frame) -> Result<Value, String> {
        Ok(match e {
            Expr::Lit(v) => v.clone(),
            Expr::List(l) => Value::List(
                l.iter()
                    .map(|e| self.eval(e, frame))
                    .collect::<Result<_, _>>()?,
            ),
            Expr::Var(n) => self.get(frame, n)?,
            Expr::Index(a, i) => {
                let a = self.eval(a, frame)?;
                let i = self.eval(i, frame)?;
                self.index(a, &i)?
            }
            Expr::Neg(a) => match self.eval(a, frame)? {
                Value::Num(n) => Value::Num(-n),
                v => return self.err(format!("-{} olmaz", v.kind())),
            },
            Expr::Not(a) => Value::Bool(!self.eval(a, frame)?.truthy()),
            Expr::And(a, b) => {
                Value::Bool(self.eval(a, frame)?.truthy() && self.eval(b, frame)?.truthy())
            }
            Expr::Or(a, b) => {
                Value::Bool(self.eval(a, frame)?.truthy() || self.eval(b, frame)?.truthy())
            }
            Expr::Op(s, a, b) => {
                let a = self.eval(a, frame)?;
                let b = self.eval(b, frame)?;
                self.op(s, a, b)?
            }
            Expr::Call(n, args) => {
                let args = args
                    .iter()
                    .map(|e| self.eval(e, frame))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(n, args)?
            }
        })
    }

    fn call(&mut self, n: &str, args: Vec<Value>) -> Result<Value, String> {
        let funcs = self.funcs;
        if let Some(f) = funcs.iter().find(|f| f.name == n) {
            if args.len() != f.params.len() {
                return self.err(format!(
                    "{n} {} değer ister, {} verildi",
                    f.params.len(),
                    args.len()
                ));
            }
            if self.depth >= DEPTH {
                return self.err("fonksiyonlar birbirini çok derin çağırdı");
            }
            self.depth += 1;
            let line = self.line;
            let mut frame: Frame = Some(f.params.iter().cloned().zip(args).collect());
            let flow = self.block(&f.body, &mut frame);
            self.depth -= 1;
            self.line = line;
            return Ok(match flow? {
                Flow::Return(v) => v,
                _ => Value::None,
            });
        }
        if let Some(b) = built_in(n) {
            return self.built_in(b, args);
        }
        // Stopping the game here: the host is told which line.
        if matches!(n, "dur" | "stop" | "стоп") {
            let line = Value::Num(self.line as f64);
            return match self.host.call(n, &[line]) {
                Some(r) => r.or_else(|m| self.err(m)),
                None => Ok(Value::None),
            };
        }
        if matches!(n, "bekle" | "wait" | "чекати") {
            return self.err(format!("{n}( ) yerine: sonra 2 {{ … }}"));
        }
        match self.host.call(n, &args) {
            Some(r) => r.or_else(|m| self.err(m)),
            None => self.err(format!("{n} diye bir fonksiyon yok")),
        }
    }

    fn num(&self, v: Option<&Value>, f: &str) -> Result<f64, String> {
        match v {
            Some(Value::Num(n)) => Ok(*n),
            _ => self.err(format!("{f}: bir sayı ister")),
        }
    }

    fn built_in(&mut self, b: &str, a: Vec<Value>) -> Result<Value, String> {
        use Value::{Bool, List, Num, Text};
        Ok(match b {
            "len" => match a.first() {
                Some(List(l)) => Num(l.len() as f64),
                Some(Text(t)) => Num(t.chars().count() as f64),
                _ => return self.err("uzunluk: liste ya da yazı ister"),
            },
            "range" => {
                let (lo, hi) = match a.len() {
                    1 => (1.0, self.num(a.first(), "aralık")?),
                    _ => (
                        self.num(a.first(), "aralık")?,
                        self.num(a.get(1), "aralık")?,
                    ),
                };
                if hi - lo > 100_000.0 {
                    return self.err("aralık çok büyük");
                }
                let (lo, hi) = (lo.ceil() as i64, hi.floor() as i64);
                List((lo..=hi).map(|i| Num(i as f64)).collect())
            }
            "push" => match a.as_slice() {
                [List(l), v] => {
                    let mut l = l.clone();
                    l.push(v.clone());
                    List(l)
                }
                _ => return self.err("ekle(liste, değer)"),
            },
            "remove" => match a.as_slice() {
                [List(l), i] => {
                    let k = self.place(i, l.len())?;
                    let mut l = l.clone();
                    l.remove(k);
                    List(l)
                }
                _ => return self.err("çıkar(liste, sıra)"),
            },
            "contains" => match a.as_slice() {
                [List(l), v] => Bool(l.contains(v)),
                [Text(t), v] => Bool(t.contains(&v.shown())),
                _ => return self.err("içerir(liste, değer)"),
            },
            "text" => Text(a.first().map(Value::shown).unwrap_or_default()),
            "number" => match a.first() {
                Some(Num(n)) => Num(*n),
                Some(Text(t)) => t.trim().replace(',', ".").parse().map_or(Value::None, Num),
                _ => Value::None,
            },
            "random" => {
                *self.seed ^= *self.seed << 13;
                *self.seed ^= *self.seed >> 7;
                *self.seed ^= *self.seed << 17;
                let r = (*self.seed >> 11) as f64 / (1u64 << 53) as f64;
                match a.as_slice() {
                    [] => Num(r),
                    [Num(lo), Num(hi)] if lo.fract() == 0.0 && hi.fract() == 0.0 => {
                        Num((lo + (r * (hi - lo + 1.0)).floor()).min(*hi))
                    }
                    [Num(lo), Num(hi)] => Num(lo + r * (hi - lo)),
                    _ => return self.err("rastgele(en az, en çok)"),
                }
            }
            "round" => Num(self.num(a.first(), "yuvarla")?.round()),
            "floor" => Num(self.num(a.first(), "aşağı")?.floor()),
            "abs" => Num(self.num(a.first(), "mutlak")?.abs()),
            "sqrt" => Num(self.num(a.first(), "karekök")?.max(0.0).sqrt()),
            "min" | "max" => {
                let all = match a.as_slice() {
                    [List(l)] => l.clone(),
                    _ => a,
                };
                let mut best: Option<f64> = None;
                for v in &all {
                    let n = self.num(Some(v), b)?;
                    best = Some(match best {
                        Some(x) if b == "min" => x.min(n),
                        Some(x) => x.max(n),
                        None => n,
                    });
                }
                best.map_or(Value::None, Num)
            }
            _ => Value::None,
        })
    }
}

impl Program {
    /// Reads the code (`first_line`: the rules' line its first line is, for what is wrong).
    /// Reads the code (`first_line`: the rules' line its first line is, for what is wrong), and
    /// the libraries after it (each after a line `kütüphane NAME`).
    pub fn parse(src: &str, first_line: usize) -> Result<Program, String> {
        let lines: Vec<&str> = src.lines().collect();
        let heads: Vec<usize> = (0..lines.len())
            .filter(|&k| library_head(lines[k]).is_some())
            .collect();
        let mut prog = Program {
            seed: 0x9e37_79b9_7f4a_7c15,
            ..Program::default()
        };
        for &k in &heads {
            let n = library_head(lines[k]).unwrap_or_default().to_string();
            if prog.libs.contains(&n) {
                return Err(format!("kütüphane {n} iki kez var"));
            }
            prog.libs.push(n);
        }
        let mut uses = Vec::new();
        // The libraries first, so what they do at the start comes first.
        for (i, &k) in heads.iter().enumerate() {
            let end = heads.get(i + 1).copied().unwrap_or(lines.len());
            let text = lines[k + 1..end].join("\n");
            prog.piece(&text, LIB * (i + 1) + 1, &mut uses)
                .map_err(|e| relabel(e, &prog.libs))?;
        }
        let main = lines[..heads.first().copied().unwrap_or(lines.len())].join("\n");
        prog.piece(&main, first_line, &mut uses)
            .map_err(|e| relabel(e, &prog.libs))?;
        for (n, line) in uses {
            if !prog.libs.contains(&n) {
                return Err(relabel(
                    format!("kod satır {line}: {n} diye bir kütüphane yok (Kütüphane'den ekle)"),
                    &prog.libs,
                ));
            }
        }
        prog.broken = vec![false; prog.events.len()];
        Ok(prog)
    }

    /// The line `n` as said to people: in the code, or in one of its libraries.
    pub fn line_name(&self, n: usize) -> String {
        where_line(n, &self.libs)
    }

    fn piece(
        &mut self,
        src: &str,
        first_line: usize,
        uses: &mut Vec<(String, usize)>,
    ) -> Result<(), String> {
        let mut p = Parser {
            toks: lex(src, first_line)?,
            at: 0,
            uses: Vec::new(),
        };
        let prog = self;
        loop {
            p.skip_lines();
            if p.done() {
                break;
            }
            let line = p.line();
            match p.peek() {
                Tok::Kw(Kw::Fn) => {
                    p.at += 1;
                    let name = p.name()?;
                    if prog.funcs.iter().any(|f| f.name == name) {
                        return p.err(format!("{name} iki kez yazılmış"));
                    }
                    p.expect("(")?;
                    let mut params = Vec::new();
                    while !p.eat(")") {
                        params.push(p.name()?);
                        if !p.eat(",") {
                            p.expect(")")?;
                            break;
                        }
                    }
                    let body = p.block()?;
                    prog.funcs.push(Func { name, params, body });
                }
                Tok::Kw(Kw::On) => {
                    p.at += 1;
                    let Tok::Event(when) = p.next() else {
                        return p.err("olay: ne zaman?");
                    };
                    let body = p.block()?;
                    prog.events.push((when, line));
                    prog.bodies.push(body);
                }
                _ => {
                    let s = p.stmt()?;
                    prog.top.push((s, line));
                }
            }
        }
        uses.append(&mut p.uses);
        Ok(())
    }

    fn run(&mut self, which: Option<usize>, host: &mut dyn Host) -> Result<(), String> {
        let body = match which {
            Some(k) => &self.bodies[k],
            None => &self.top,
        };
        let mut r = Run {
            funcs: &self.funcs,
            trace: self.tracing.then_some(&mut self.trace),
            libs: &self.libs,
            later: &mut self.later,
            globals: &mut self.globals,
            host,
            seed: &mut self.seed,
            budget: BUDGET,
            depth: 0,
            line: 0,
        };
        r.block(body, &mut None)
            .map(|_| ())
            .map_err(|e| relabel(e, &self.libs))
    }

    /// Runs what is outside functions and events, once.
    pub fn start(&mut self, host: &mut dyn Host) -> Result<(), String> {
        if self.started {
            return Ok(());
        }
        self.started = true;
        self.run(None, host)
    }

    /// Runs event `k`. One that went wrong once is not run again (and says nothing more).
    pub fn event(&mut self, k: usize, host: &mut dyn Host) -> Result<(), String> {
        if self.broken.get(k).copied().unwrap_or(true) {
            return Ok(());
        }
        let r = self.run(Some(k), host);
        if r.is_err() {
            self.broken[k] = true;
        }
        r
    }

    /// The game went on `dt` seconds: the `sonra` blocks due now run, in the order they were
    /// put off. What goes wrong is given (the first thing), and the rest still run.
    pub fn wait(&mut self, dt: f64, host: &mut dyn Host) -> Result<(), String> {
        if self.later.is_empty() {
            return Ok(());
        }
        let mut due = Vec::new();
        for l in &mut self.later {
            l.0 -= dt;
        }
        let mut k = 0;
        while k < self.later.len() {
            if self.later[k].0 <= 0.0 {
                due.push(self.later.remove(k));
            } else {
                k += 1;
            }
        }
        let mut first = Ok(());
        for (_, b, mut frame) in due {
            let mut r = Run {
                funcs: &self.funcs,
                trace: self.tracing.then_some(&mut self.trace),
                libs: &self.libs,
                later: &mut self.later,
                globals: &mut self.globals,
                host,
                seed: &mut self.seed,
                budget: BUDGET,
                depth: 0,
                line: 0,
            };
            let r = r.block(&b, &mut frame);
            if first.is_ok() {
                first = r.map(|_| ()).map_err(|e| relabel(e, &self.libs));
            }
        }
        first
    }

    /// Where the code stands, as lines of a saved game: whether it has started, and its names'
    /// values written as code.
    pub fn save_lines(&self) -> Vec<String> {
        let mut out = vec![format!("code {}", u8::from(self.started))];
        for (n, v) in &self.globals {
            out.push(format!("codevar\t{n}\t{}", v.source()));
        }
        out
    }

    /// Takes up one line made by `save_lines`; false if it is not one of them.
    pub fn load_line(&mut self, line: &str) -> Result<bool, String> {
        if let Some(rest) = line.strip_prefix("code ") {
            self.started = rest == "1";
            self.globals.clear();
            return Ok(true);
        }
        let Some(rest) = line.strip_prefix("codevar\t") else {
            return Ok(false);
        };
        let (n, src) = rest.split_once('\t').ok_or("code: a name and its value")?;
        let v = constant(src)?;
        match self.globals.iter_mut().find(|x| x.0 == n) {
            Some(x) => x.1 = v,
            None => self.globals.push((n.to_string(), v)),
        }
        Ok(true)
    }
}

/// A value written as code with nothing but values in it (a saved game's).
fn constant(src: &str) -> Result<Value, String> {
    struct None_;
    impl Host for None_ {
        fn get(&mut self, _: &str) -> Option<Value> {
            None
        }
        fn set(&mut self, _: &str, _: &Value) -> bool {
            false
        }
        fn call(&mut self, _: &str, _: &[Value]) -> Option<Result<Value, String>> {
            None
        }
    }
    let mut p = Parser {
        toks: lex(src, 1)?,
        at: 0,
        uses: Vec::new(),
    };
    let e = p.expr()?;
    let mut seed = 1;
    let mut globals = Vec::new();
    let mut host = None_;
    let mut later = Vec::new();
    let mut r = Run {
        funcs: &[],
        trace: None,
        libs: &[],
        later: &mut later,
        globals: &mut globals,
        host: &mut host,
        seed: &mut seed,
        budget: 10_000,
        depth: DEPTH,
        line: 1,
    };
    r.eval(&e, &mut None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game with one number (`puan`), saying what it is told.
    #[derive(Default)]
    struct Game {
        puan: f64,
        said: Vec<String>,
    }
    impl Host for Game {
        fn get(&mut self, n: &str) -> Option<Value> {
            (n == "puan").then_some(Value::Num(self.puan))
        }
        fn set(&mut self, n: &str, v: &Value) -> bool {
            match (n, v) {
                ("puan", Value::Num(x)) => {
                    self.puan = *x;
                    true
                }
                _ => false,
            }
        }
        fn call(&mut self, n: &str, a: &[Value]) -> Option<Result<Value, String>> {
            (n == "söyle" || n == "say").then(|| {
                self.said
                    .push(a.iter().map(Value::shown).collect::<Vec<_>>().join(" "));
                Ok(Value::None)
            })
        }
    }

    fn run(src: &str) -> (Program, Game) {
        let mut p = Program::parse(src, 1).unwrap();
        let mut g = Game::default();
        p.start(&mut g).unwrap();
        (p, g)
    }

    #[test]
    fn numbers_text_lists_loops_and_functions() {
        let (p, g) = run(r#"
            # Fibonacci, by a function calling itself.
            fonk fib(n) {
                eğer n < 2 { dön n }
                dön fib(n - 1) + fib(n - 2)
            }
            toplam = 0
            her i içinde aralık(1, 10) { toplam += i }
            liste = []
            her x içinde [3, 1, 2] { liste = ekle(liste, x * 2) }
            liste[2] = 100
            n = 0
            iken doğru {
                n += 1
                eğer n % 2 == 0 { devam }
                eğer n > 7 { kır }
            }
            söyle("fib", fib(15), "toplam", toplam, liste, uzunluk("şeker"), 7 / 2)
            eğer değil (1 > 2) ve (yok == yok veya yanlış) { söyle("evet") } değilse eğer 1 { söyle("hayır") } değilse { söyle("?") }
            puan = puan + 5
        "#);
        assert_eq!(g.said[0], "fib 610 toplam 55 [6, 100, 4] 5 3.5");
        assert_eq!(g.said[1], "evet");
        assert_eq!(g.puan, 5.0); // the rules' number, not a name of the code's own
        let n = p.globals.iter().find(|x| x.0 == "n").unwrap();
        assert_eq!(n.1, Value::Num(9.0));
    }

    #[test]
    fn english_and_ukrainian_read_the_same() {
        let (_, en) = run(
            "fn twice(x) { return x * 2 }\nfor i in range(3) { if i == 2 { say(twice(i)) } else { say(\"no\") } }",
        );
        let (_, uk) = run(
            "функ двічі(x) { повернути x * 2 }\nдля i в діапазон(3) { якщо i == 2 { say(двічі(i)) } інакше { say(\"ні\") } }",
        );
        assert_eq!(en.said, ["no", "4", "no"]);
        assert_eq!(uk.said, ["ні", "4", "ні"]);
    }

    #[test]
    fn events_are_kept_for_the_rules() {
        let p = Program::parse(
            "x = 1\nolay aldı anahtar {\n  söyle(\"a\")\n}\nwhen every 5 { x += 1 }",
            10,
        )
        .unwrap();
        assert_eq!(
            p.events,
            [
                ("aldı anahtar".to_string(), 11),
                ("every 5".to_string(), 14)
            ]
        );
        let mut p = p;
        let mut g = Game::default();
        p.start(&mut g).unwrap();
        p.event(0, &mut g).unwrap();
        p.event(1, &mut g).unwrap();
        p.event(1, &mut g).unwrap();
        assert_eq!(g.said, ["a"]);
        assert_eq!(p.globals, [("x".to_string(), Value::Num(3.0))]);
    }

    #[test]
    fn what_is_wrong_says_where() {
        let e = Program::parse("a = len([1, 2\nb = 3", 1).unwrap_err();
        assert!(e.starts_with("kod satır 1:"), "{e}");
        let e = Program::parse("a = 1\nb = (2 +\n", 5).unwrap_err();
        assert!(e.starts_with("kod satır 6"), "{e}");
        assert!(Program::parse("eğer 1 { ", 1).is_err());
        assert!(Program::parse("a = \"yarım", 1).is_err());
        let mut p = Program::parse("x = 1\nx = y + 1", 1).unwrap();
        let e = p.start(&mut Game::default()).unwrap_err();
        assert!(e.contains("satır 2") && e.contains("y"), "{e}");
        let mut p = Program::parse("l = [1]\nsöyle(l[3])", 1).unwrap();
        assert!(p.start(&mut Game::default()).is_err());
        let mut p = Program::parse("a = 1 / 0", 1).unwrap();
        assert!(p.start(&mut Game::default()).unwrap_err().contains("sıfır"));
    }

    #[test]
    fn a_loop_that_never_ends_is_stopped_and_an_event_gone_wrong_stays_off() {
        let mut p = Program::parse(
            "olay her 1 { iken doğru { } }\nfonk f(n) { dön f(n + 1) }\nolay her 2 { f(1) }",
            1,
        )
        .unwrap();
        let mut g = Game::default();
        p.start(&mut g).unwrap();
        assert!(p.event(0, &mut g).unwrap_err().contains("uzun"));
        assert!(p.event(0, &mut g).is_ok()); // not run again
        assert!(p.event(1, &mut g).unwrap_err().contains("derin"));
    }

    #[test]
    fn its_names_are_saved_and_read_back() {
        let (p, _) = run("a = 3.25\nb = \"Kaan \\\"Brug\\\"\"\nc = [1, [doğru, yok], -2]");
        let lines = p.save_lines();
        let mut q = Program::parse("a = 0", 1).unwrap();
        for l in &lines {
            assert!(q.load_line(l).unwrap());
        }
        assert!(q.started);
        assert_eq!(q.globals, p.globals);
        assert!(!q.load_line("number\tx\t1").unwrap());
        assert!(q.load_line("codevar\tz\tfoo(1)").is_err());
    }

    #[test]
    fn put_off_with_after() {
        let (mut p, mut g) = run(r#"
            fonk sırayla(ad) {
                her i içinde aralık(3) {
                    sonra i { söyle(ad, i) }
                }
            }
            sırayla("a")
            sonra 0.5 { söyle("yarım") }
        "#);
        assert!(g.said.is_empty());
        p.wait(0.6, &mut g).unwrap();
        assert_eq!(g.said, ["yarım"]);
        p.wait(0.5, &mut g).unwrap();
        p.wait(1.0, &mut g).unwrap();
        p.wait(1.0, &mut g).unwrap();
        assert_eq!(g.said, ["yarım", "a 1", "a 2", "a 3"]);
        let mut p = Program::parse("bekle(2)", 1).unwrap();
        assert!(p.start(&mut g).unwrap_err().contains("sonra 2"));
    }

    #[test]
    fn libraries_and_the_lines_run() {
        let src = "kullan araçlar\nsöyle(kare(3))\nkütüphane araçlar\n# Ortak fonksiyonlar\nfonk kare(n) { dön n * n }\nfonk bozuk() { dön yok + 1 }\nkütüphane boş";
        let (mut p, mut g) = run(src);
        assert_eq!(g.said, ["9"]);
        assert_eq!(p.libs, ["araçlar", "boş"]);
        // A mistake in a library says where in it.
        let mut q = Program::parse(
            "x = bozuk()\nkütüphane araçlar\n\nfonk bozuk() { dön yok + 1 }",
            1,
        )
        .unwrap();
        let e = q.start(&mut g).unwrap_err();
        assert!(e.starts_with("kütüphane araçlar satır 2:"), "{e}");
        let e = Program::parse("kullan yok_böyle", 1).unwrap_err();
        assert!(e.contains("yok_böyle diye bir kütüphane yok"), "{e}");
        let e = Program::parse("x = 1\nkütüphane a\nfonk f( {", 1).unwrap_err();
        assert!(e.starts_with("kütüphane a satır 1:"), "{e}");
        // The lines run, when asked.
        p.tracing = true;
        let mut r =
            Program::parse("a = 1\nher i içinde aralık(2) { a += i }\nsöyle(a)", 1).unwrap();
        r.tracing = true;
        r.start(&mut g).unwrap();
        assert_eq!(
            r.trace,
            [
                "satır 1: a = 1",
                "satır 2",
                "satır 2: i = 1",
                "satır 2: a = 2",
                "satır 2: i = 2",
                "satır 2: a = 4",
                "satır 3"
            ]
        );
    }

    #[test]
    fn random_stays_inside() {
        let (p, _) = run("l = []\nher i içinde aralık(200) { l = ekle(l, rastgele(1, 6)) }");
        let Value::List(l) = &p.globals[0].1 else {
            panic!()
        };
        let all: Vec<f64> = l
            .iter()
            .map(|v| if let Value::Num(n) = v { *n } else { 0.0 })
            .collect();
        assert!(
            all.iter()
                .all(|n| (1.0..=6.0).contains(n) && n.fract() == 0.0)
        );
        assert!((1..=6).all(|k| all.contains(&(k as f64))));
    }
}
