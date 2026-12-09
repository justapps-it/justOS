//! Calcolatrice: whole expressions in the right order (powers first, then
//! × and ÷, then the sums; brackets before all), in decimal fixed point
//! (the kernel has no floating point): twelve decimals, results up to a
//! thousand billion billion.
//!
//! On the left the two layouts (Base, Scientifica), the past calculations
//! (a click takes a result back) and the memory. On the right the
//! expression being written, the number and the keys. Scientifica adds
//! brackets, x², √, xʸ, 1/x, π, e, n! and the memory keys.
//!
//! Keys: digits, "," or "." for the decimals, + - * x / : ^ ( ) % !,
//! Invio or = for the result, Backspace removes a digit, Esc or Canc
//! clears. Ctrl+C copies the number, Ctrl+V pastes one, Ctrl+1 and Ctrl+2
//! the layouts, M adds the number to the memory, N takes it away and R
//! recalls it.
//!
//! The past calculations and the layout are kept in
//! `sys:/home/.cache/calculator`.

use crate::dev::input::{Key, KeyEvent};
use crate::fs;
use crate::gui::gfx::{Canvas, Rect};
use crate::gui::text::{self, Font};
use crate::gui::ui::{self, Anim};
use crate::gui::wm::{self, Action, App};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const SCALE: i128 = 1_000_000_000_000;
const DECIMALS: u32 = 12;
/// Larger results are an error.
const LIMIT: i128 = 1_000_000_000_000_000_000_000 * SCALE;
const PI: i128 = 3_141_592_653_590;
const E: i128 = 2_718_281_828_459;

const FILE: &str = "sys:/home/.cache/calculator";
const SIDEBAR: i32 = 250;
const HISTORY_ROW: i32 = 52;
const HISTORY_MAX: usize = 100;
/// Where the keys start, below the number.
const DISPLAY_H: i32 = 200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tok {
    Num(i128),
    Op(Op),
    Open,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    Digit(u8),
    Comma,
    Op(Op),
    Equals,
    Clear,
    Sign,
    Percent,
    Open,
    Close,
    Square,
    Root,
    Inverse,
    Factorial,
    Pi,
    E,
    MemAdd,
    MemSub,
    MemRecall,
}

/// What kind of key: its colours.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Digit,
    Func,
    Op,
    Sci,
}

type Pad = &'static [&'static [(&'static str, K)]];

const BASE: Pad = &[
    &[("AC", K::Clear), ("±", K::Sign), ("%", K::Percent), ("÷", K::Op(Op::Div))],
    &[("7", K::Digit(7)), ("8", K::Digit(8)), ("9", K::Digit(9)), ("×", K::Op(Op::Mul))],
    &[("4", K::Digit(4)), ("5", K::Digit(5)), ("6", K::Digit(6)), ("−", K::Op(Op::Sub))],
    &[("1", K::Digit(1)), ("2", K::Digit(2)), ("3", K::Digit(3)), ("+", K::Op(Op::Add))],
    &[("0", K::Digit(0)), ("", K::Digit(0)), (",", K::Comma), ("=", K::Equals)],
];

const SCI: Pad = &[
    &[("(", K::Open), (")", K::Close), ("AC", K::Clear), ("±", K::Sign), ("%", K::Percent), ("÷", K::Op(Op::Div))],
    &[("x²", K::Square), ("√", K::Root), ("7", K::Digit(7)), ("8", K::Digit(8)), ("9", K::Digit(9)), ("×", K::Op(Op::Mul))],
    &[("x^y", K::Op(Op::Pow)), ("1/x", K::Inverse), ("4", K::Digit(4)), ("5", K::Digit(5)), ("6", K::Digit(6)), ("−", K::Op(Op::Sub))],
    &[("π", K::Pi), ("e", K::E), ("1", K::Digit(1)), ("2", K::Digit(2)), ("3", K::Digit(3)), ("+", K::Op(Op::Add))],
    &[("M+", K::MemAdd), ("MR", K::MemRecall), ("0", K::Digit(0)), ("", K::Digit(0)), (",", K::Comma), ("=", K::Equals)],
];

/// Keys drawn with a symbol (the font has no √ and no π).
fn key_icon(k: K) -> Option<&'static str> {
    match k {
        K::Root => Some("radical"),
        K::Pi => Some("pi"),
        _ => None,
    }
}

fn look(k: K) -> Look {
    match k {
        K::Digit(_) | K::Comma => Look::Digit,
        K::Clear | K::Sign | K::Percent => Look::Func,
        K::Op(Op::Pow) => Look::Sci,
        K::Op(_) | K::Equals => Look::Op,
        _ => Look::Sci,
    }
}

/// The number being written, or one that stands (a result, a recalled
/// memory, π).
#[derive(Clone, PartialEq, Eq)]
enum Cur {
    None,
    Typing(String),
    Value(i128),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hot {
    Mode(usize),
    Key(usize, usize),
    History(usize),
    ClearHistory,
    ClearMemory,
}

pub struct Calculator {
    sci: bool,
    tokens: Vec<Tok>,
    cur: Cur,
    /// The last result: an operation pressed first works on it.
    last: i128,
    /// The calculation just done, shown above its result ("12 + 3 =").
    done: Option<String>,
    /// The last operation, repeated by pressing = again.
    repeat: Option<(Op, i128)>,
    error: Option<&'static str>,
    memory: i128,
    history: Vec<(String, i128)>,
    history_scroll: i32,
    hot: Option<Hot>,
    last_area: Rect,
    /// The key pressed last, lit for a moment.
    flash: Option<((usize, usize), Anim)>,
}

// ---- Numbers -------------------------------------------------------------

fn parse(s: &str) -> i128 {
    let (int, frac) = s.split_once(',').unwrap_or((s, ""));
    let mut v: i128 = 0;
    for d in int.bytes().filter(u8::is_ascii_digit) {
        v = v.saturating_mul(10).saturating_add((d - b'0') as i128);
    }
    let mut v = v.saturating_mul(SCALE);
    let mut unit = SCALE / 10;
    for d in frac.bytes().filter(u8::is_ascii_digit).take(DECIMALS as usize) {
        v += (d - b'0') as i128 * unit;
        unit /= 10;
    }
    if s.starts_with('-') {
        -v
    } else {
        v
    }
}

/// Groups thousands with dots, as written in Italian.
fn group(int: &str) -> String {
    let mut out = String::new();
    let n = int.len();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// A value for the display, with at most `digits` significant digits.
fn format(v: i128, digits: usize) -> String {
    let neg = v < 0;
    let a = v.unsigned_abs();
    let int = a / SCALE as u128;
    let mut frac = a % SCALE as u128;
    let int_s = format!("{int}");
    // As many decimals as fit, rounded.
    let room = digits.saturating_sub(int_s.len()).min(DECIMALS as usize);
    let cut = 10u128.pow(DECIMALS - room as u32);
    let mut int = int;
    frac = (frac + cut / 2) / cut;
    if room > 0 && frac >= 10u128.pow(room as u32) {
        frac = 0;
        int += 1;
    } else if room == 0 && (a % SCALE as u128) >= SCALE as u128 / 2 {
        int += 1;
    }
    let mut out = String::new();
    if neg && (int != 0 || frac != 0) {
        out.push('-');
    }
    out.push_str(&group(&format!("{int}")));
    if room > 0 && frac != 0 {
        let mut f = format!("{frac:0width$}", width = room);
        while f.ends_with('0') {
            f.pop();
        }
        out.push(',');
        out.push_str(&f);
    }
    out
}

/// The number as typed, grouped ("1.234,5").
fn typed(s: &str) -> String {
    let (int, frac) = match s.split_once(',') {
        Some((i, f)) => (i, Some(f)),
        None => (s, None),
    };
    let (sign, int) = match int.strip_prefix('-') {
        Some(i) => ("-", i),
        None => ("", int),
    };
    let mut out = format!("{sign}{}", group(if int.is_empty() { "0" } else { int }));
    if let Some(f) = frac {
        out.push(',');
        out.push_str(f);
    }
    out
}

fn op_symbol(op: Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "−",
        Op::Mul => "×",
        Op::Div => "÷",
        Op::Pow => "^",
    }
}

fn prec(op: Op) -> u8 {
    match op {
        Op::Add | Op::Sub => 1,
        Op::Mul | Op::Div => 2,
        Op::Pow => 3,
    }
}

fn apply(a: i128, op: Op, b: i128) -> Option<i128> {
    let r = match op {
        Op::Add => a.checked_add(b)?,
        Op::Sub => a.checked_sub(b)?,
        Op::Mul => match a.checked_mul(b) {
            Some(p) => p / SCALE,
            // Too big for exact: drop half the decimals of each first.
            None => (a / 1_000_000).checked_mul(b / 1_000_000)?,
        },
        Op::Div => {
            if b == 0 {
                return None;
            }
            match a.checked_mul(SCALE) {
                Some(p) => p / b,
                None => (a / b).checked_mul(SCALE)?,
            }
        }
        Op::Pow => {
            // Whole exponents only.
            if b % SCALE != 0 || (b / SCALE).abs() > 4096 {
                return None;
            }
            let n = (b / SCALE).unsigned_abs();
            let mut r = SCALE;
            let mut base = a;
            let mut e = n;
            while e > 0 {
                if e & 1 == 1 {
                    r = apply(r, Op::Mul, base)?;
                }
                e >>= 1;
                if e > 0 {
                    base = apply(base, Op::Mul, base)?;
                }
            }
            if b < 0 {
                apply(SCALE, Op::Div, r)?
            } else {
                r
            }
        }
    };
    (r.abs() < LIMIT).then_some(r)
}

/// The square root (Newton's method on integers).
fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1u128 << (128 - n.leading_zeros()).div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

fn sqrt(v: i128) -> Option<i128> {
    if v < 0 {
        return None;
    }
    let v = v as u128;
    // v × SCALE has the root in fixed point; for very big numbers fewer
    // decimals.
    Some(match v.checked_mul(SCALE as u128) {
        Some(p) => isqrt(p) as i128,
        None => (isqrt(v) * 1_000_000) as i128,
    })
}

fn factorial(v: i128) -> Option<i128> {
    if v < 0 || v % SCALE != 0 || v / SCALE > 40 {
        return None;
    }
    let mut r = SCALE;
    for i in 2..=(v / SCALE) {
        r = r.checked_mul(i)?;
    }
    (r < LIMIT).then_some(r)
}

fn reduce(out: &mut Vec<i128>, op: Op) -> Option<()> {
    let b = out.pop()?;
    let a = out.pop()?;
    out.push(apply(a, op, b)?);
    Some(())
}

/// The value of a whole expression, × and ÷ before + and −, powers first
/// (from the right), brackets before all.
fn eval(tokens: &[Tok]) -> Option<i128> {
    let mut out: Vec<i128> = Vec::new();
    let mut ops: Vec<Tok> = Vec::new();
    for &t in tokens {
        match t {
            Tok::Num(v) => out.push(v),
            Tok::Open => ops.push(Tok::Open),
            Tok::Close => loop {
                match ops.pop()? {
                    Tok::Open => break,
                    Tok::Op(o) => reduce(&mut out, o)?,
                    _ => return None,
                }
            },
            Tok::Op(o) => {
                while let Some(&Tok::Op(top)) = ops.last() {
                    if prec(top) > prec(o) || (prec(top) == prec(o) && o != Op::Pow) {
                        ops.pop();
                        reduce(&mut out, top)?;
                    } else {
                        break;
                    }
                }
                ops.push(Tok::Op(o));
            }
        }
    }
    while let Some(t) = ops.pop() {
        if let Tok::Op(o) = t {
            reduce(&mut out, o)?;
        }
    }
    (out.len() == 1).then(|| out[0])
}

fn tokens_text(tokens: &[Tok]) -> String {
    let mut s = String::new();
    for t in tokens {
        match t {
            Tok::Num(v) => s.push_str(&format(*v, 12)),
            Tok::Op(o) => {
                s.push(' ');
                s.push_str(op_symbol(*o));
                s.push(' ');
            }
            Tok::Open => s.push('('),
            Tok::Close => s.push(')'),
        }
    }
    s
}

/// A number pasted: "1.234,5", "1234.5", "-3".
fn pasted(s: &str) -> Option<String> {
    let s: String = s.trim().chars().filter(|c| !c.is_whitespace()).collect();
    let neg = s.starts_with('-');
    let body = s.trim_start_matches(['-', '+']);
    let norm = if body.contains(',') {
        body.replace('.', "")
    } else if body.matches('.').count() == 1 {
        body.replace('.', ",")
    } else {
        body.replace('.', "")
    };
    if norm.is_empty() || !norm.chars().all(|c| c.is_ascii_digit() || c == ',') || norm.matches(',').count() > 1 {
        return None;
    }
    Some(if neg { format!("-{norm}") } else { norm })
}

impl Calculator {
    pub fn new() -> Calculator {
        let saved = fs::abs(FILE).and_then(|p| fs::read_file(&p)).map(|b| String::from(String::from_utf8_lossy(&b))).unwrap_or_default();
        let mut sci = false;
        let mut memory = 0;
        let mut history = Vec::new();
        for l in saved.lines() {
            if let Some(v) = l.strip_prefix("mode=") {
                sci = v == "sci";
            } else if let Some(v) = l.strip_prefix("memory=") {
                memory = v.parse().unwrap_or(0);
            } else if let Some((e, r)) = l.split_once('\t') {
                if let Ok(r) = r.parse::<i128>() {
                    history.push((String::from(e), r));
                }
            }
        }
        Calculator {
            sci,
            tokens: Vec::new(),
            cur: Cur::None,
            last: 0,
            done: None,
            repeat: None,
            error: None,
            memory,
            history,
            history_scroll: 0,
            hot: None,
            last_area: Rect::new(0, 0, 0, 0),
            flash: None,
        }
    }

    fn save(&self) {
        let mut out = format!("mode={}\nmemory={}\n", if self.sci { "sci" } else { "base" }, self.memory);
        for (e, r) in self.history.iter().take(HISTORY_MAX) {
            out.push_str(&format!("{e}\t{r}\n"));
        }
        if let Ok(dir) = fs::abs("sys:/home/.cache") {
            if !fs::exists(&dir) {
                let _ = fs::make_dir(&dir);
            }
        }
        if let Ok(p) = fs::abs(FILE) {
            let _ = fs::write_file(&p, out.as_bytes());
        }
    }

    fn pad(&self) -> Pad {
        if self.sci {
            SCI
        } else {
            BASE
        }
    }

    /// The number the next operation works on, if there is one.
    fn number(&self) -> Option<i128> {
        match &self.cur {
            Cur::Typing(s) => Some(parse(s)),
            Cur::Value(v) => Some(*v),
            Cur::None if self.tokens.is_empty() => Some(self.last),
            Cur::None => None,
        }
    }

    fn open_brackets(&self) -> usize {
        let o = self.tokens.iter().filter(|t| **t == Tok::Open).count();
        let c = self.tokens.iter().filter(|t| **t == Tok::Close).count();
        o.saturating_sub(c)
    }

    /// The number shown big.
    fn display(&self) -> String {
        if let Some(e) = self.error {
            return String::from(e);
        }
        match &self.cur {
            Cur::Typing(s) => typed(s),
            Cur::Value(v) => format(*v, 12),
            Cur::None => match self.tokens.iter().rev().find_map(|t| if let Tok::Num(v) = t { Some(*v) } else { None }) {
                Some(v) if matches!(self.tokens.last(), Some(Tok::Op(_) | Tok::Close)) => format(v, 12),
                _ => format(self.last, 12),
            },
        }
    }

    /// The expression above the number.
    fn expression(&self) -> String {
        if let Some(d) = &self.done {
            return d.clone();
        }
        let mut s = tokens_text(&self.tokens);
        match &self.cur {
            Cur::Typing(t) => s.push_str(&typed(t)),
            Cur::Value(v) if !self.tokens.is_empty() => s.push_str(&format(*v, 12)),
            _ => {}
        }
        for _ in 0..self.open_brackets() {
            s.push(')');
        }
        s
    }

    fn fail(&mut self, why: &'static str) {
        self.error = Some(why);
        self.tokens.clear();
        self.cur = Cur::None;
        self.repeat = None;
        self.done = None;
    }

    /// A function of the number (x², √...): the number becomes its result.
    fn unary(&mut self, f: impl Fn(i128) -> Option<i128>, why: &'static str) {
        let Some(v) = self.number() else { return };
        match f(v) {
            Some(r) => {
                self.cur = Cur::Value(r);
                self.done = None;
            }
            None => self.fail(why),
        }
    }

    fn press_key(&mut self, k: K) {
        if self.error.is_some() {
            self.error = None;
            self.last = 0;
            if k == K::Clear {
                return;
            }
        }
        if !matches!(k, K::Equals | K::MemAdd | K::MemSub) {
            self.done = None;
        }
        match k {
            K::Digit(d) => {
                if matches!(self.tokens.last(), Some(Tok::Close)) && self.cur == Cur::None {
                    return;
                }
                let mut s = match &self.cur {
                    Cur::Typing(s) => s.clone(),
                    _ => String::new(),
                };
                if s.bytes().filter(u8::is_ascii_digit).count() >= 15 {
                    return;
                }
                if s == "0" {
                    s.clear();
                } else if s == "-0" {
                    s = String::from("-");
                }
                s.push((b'0' + d) as char);
                self.cur = Cur::Typing(s);
            }
            K::Comma => {
                let mut s = match &self.cur {
                    Cur::Typing(s) => s.clone(),
                    _ => String::new(),
                };
                if s.is_empty() || s == "-" {
                    s.push('0');
                }
                if !s.contains(',') {
                    s.push(',');
                }
                self.cur = Cur::Typing(s);
            }
            K::Clear => {
                if matches!(self.cur, Cur::Typing(_)) {
                    self.cur = Cur::None;
                } else {
                    self.tokens.clear();
                    self.cur = Cur::None;
                    self.last = 0;
                    self.repeat = None;
                }
            }
            K::Sign => match &mut self.cur {
                Cur::Typing(s) => {
                    if let Some(rest) = s.strip_prefix('-') {
                        *s = String::from(rest);
                    } else {
                        s.insert(0, '-');
                    }
                }
                Cur::Value(v) => *v = -*v,
                Cur::None => {
                    if self.tokens.is_empty() {
                        self.cur = Cur::Value(-self.last);
                    } else {
                        self.cur = Cur::Typing(String::from("-"));
                    }
                }
            },
            K::Percent => {
                // 50 + 10% is 55; otherwise a hundredth.
                let base = match self.tokens.as_slice() {
                    [.., Tok::Num(a), Tok::Op(Op::Add | Op::Sub)] => Some(*a),
                    _ => None,
                };
                self.unary(
                    |v| match base {
                        Some(a) => apply(a, Op::Mul, v).map(|p| p / 100),
                        None => Some(v / 100),
                    },
                    "Errore",
                );
            }
            K::Open => {
                if matches!(self.cur, Cur::None) && !matches!(self.tokens.last(), Some(Tok::Num(_) | Tok::Close)) {
                    self.tokens.push(Tok::Open);
                } else if self.cur != Cur::None {
                    // "2(" is 2 × (.
                    if let Some(v) = self.number() {
                        self.tokens.push(Tok::Num(v));
                        self.tokens.push(Tok::Op(Op::Mul));
                        self.tokens.push(Tok::Open);
                        self.cur = Cur::None;
                    }
                }
            }
            K::Close => {
                if self.open_brackets() == 0 {
                    return;
                }
                match self.cur.clone() {
                    Cur::None if matches!(self.tokens.last(), Some(Tok::Close)) => self.tokens.push(Tok::Close),
                    Cur::None => {}
                    _ => {
                        if let Some(v) = self.number() {
                            self.tokens.push(Tok::Num(v));
                            self.tokens.push(Tok::Close);
                            self.cur = Cur::None;
                        }
                    }
                }
            }
            K::Op(op) => {
                if self.cur != Cur::None || self.tokens.is_empty() {
                    let Some(v) = self.number() else { return };
                    self.tokens.push(Tok::Num(v));
                    self.cur = Cur::None;
                } else if let Some(Tok::Op(_)) = self.tokens.last() {
                    self.tokens.pop();
                } else if let Some(Tok::Open) = self.tokens.last() {
                    return;
                }
                self.tokens.push(Tok::Op(op));
                self.repeat = None;
            }
            K::Equals => self.equals(),
            K::Square => self.unary(|v| apply(v, Op::Mul, v), "Troppo grande"),
            K::Root => self.unary(sqrt, "Errore"),
            K::Inverse => self.unary(|v| apply(SCALE, Op::Div, v), "Non si divide per zero"),
            K::Factorial => self.unary(factorial, "Solo interi da 0 a 40"),
            K::Pi => self.cur = Cur::Value(PI),
            K::E => self.cur = Cur::Value(E),
            K::MemAdd | K::MemSub => {
                let v = self.number().unwrap_or(self.last);
                let r = if k == K::MemAdd { self.memory.checked_add(v) } else { self.memory.checked_sub(v) };
                if let Some(r) = r {
                    self.memory = r;
                    self.save();
                }
                if let Cur::Typing(s) = &self.cur {
                    self.cur = Cur::Value(parse(s));
                }
            }
            K::MemRecall => self.cur = Cur::Value(self.memory),
        }
    }

    fn equals(&mut self) {
        // = again repeats the last operation.
        if self.tokens.is_empty() {
            let v = self.number().unwrap_or(self.last);
            let Some((op, b)) = self.repeat else {
                if let Cur::Typing(s) = &self.cur {
                    self.cur = Cur::Value(parse(s));
                }
                return;
            };
            match apply(v, op, b) {
                Some(r) => {
                    let expr = format!("{} {} {}", format(v, 12), op_symbol(op), format(b, 12));
                    self.finish(expr, r);
                }
                None => self.fail(if op == Op::Div && b == 0 { "Non si divide per zero" } else { "Errore" }),
            }
            return;
        }
        let mut toks = self.tokens.clone();
        match self.cur {
            Cur::None => {
                while matches!(toks.last(), Some(Tok::Op(_) | Tok::Open)) {
                    toks.pop();
                }
            }
            _ => {
                if let Some(v) = self.number() {
                    toks.push(Tok::Num(v));
                }
            }
        }
        let open = toks.iter().filter(|t| **t == Tok::Open).count().saturating_sub(toks.iter().filter(|t| **t == Tok::Close).count());
        for _ in 0..open {
            toks.push(Tok::Close);
        }
        self.repeat = match toks.as_slice() {
            [Tok::Num(_), Tok::Op(o), Tok::Num(b)] => Some((*o, *b)),
            _ => None,
        };
        let divides_by_zero = toks.windows(2).any(|w| w == [Tok::Op(Op::Div), Tok::Num(0)]);
        match eval(&toks) {
            Some(r) => {
                let expr = tokens_text(&toks);
                self.finish(expr, r);
            }
            None => self.fail(if divides_by_zero { "Non si divide per zero" } else { "Errore" }),
        }
    }

    fn finish(&mut self, expr: String, r: i128) {
        self.history.insert(0, (expr.clone(), r));
        self.history.truncate(HISTORY_MAX);
        self.history_scroll = 0;
        self.save();
        self.done = Some(format!("{expr} ="));
        self.tokens.clear();
        self.cur = Cur::Value(r);
        self.last = r;
    }

    fn backspace(&mut self) {
        self.done = None;
        match &mut self.cur {
            Cur::Typing(s) => {
                s.pop();
                if s.is_empty() || s == "-" {
                    self.cur = Cur::None;
                }
            }
            Cur::Value(_) => self.cur = Cur::None,
            Cur::None => {
                // The last operation or bracket.
                if matches!(self.tokens.last(), Some(Tok::Op(_) | Tok::Open | Tok::Close)) {
                    self.tokens.pop();
                    if let Some(Tok::Num(v)) = self.tokens.last().copied() {
                        self.tokens.pop();
                        self.cur = Cur::Value(v);
                    }
                }
            }
        }
    }

    // ---- Where things are ---------------------------------------------

    fn main(area: Rect) -> Rect {
        Rect::new(area.x + SIDEBAR + wm::GAP, area.y, area.w - SIDEBAR - wm::GAP, area.h)
    }

    fn mode_rect(area: Rect) -> Rect {
        Rect::new(area.x + 14, area.y + 14, SIDEBAR - 28, 34)
    }

    fn history_rect(&self, area: Rect) -> Rect {
        let top = area.y + 96;
        let bottom = area.bottom() - if self.memory != 0 { 132 } else { 64 };
        Rect::new(area.x + 10, top, SIDEBAR - 20, bottom - top)
    }

    fn history_row(&self, area: Rect, i: usize) -> Rect {
        let r = self.history_rect(area);
        Rect::new(r.x, r.y + i as i32 * HISTORY_ROW - self.history_scroll, r.w, HISTORY_ROW - 2)
    }

    fn clear_history_rect(area: Rect) -> Rect {
        Rect::new(area.x + 16, area.bottom() - 16 - 36, SIDEBAR - 32, 36)
    }

    fn memory_rect(area: Rect) -> Rect {
        Rect::new(area.x + 16, area.bottom() - 16 - 36 - 12 - 58, SIDEBAR - 32, 58)
    }

    fn clear_memory_rect(area: Rect) -> Rect {
        let m = Self::memory_rect(area);
        Rect::new(m.right() - 12 - 30, m.y + (m.h - 30) / 2, 30, 30)
    }

    fn key_rect(&self, area: Rect, row: usize, col: usize) -> Rect {
        let m = Self::main(area);
        let pad = 16;
        let gap = if self.sci { 8 } else { 10 };
        let cols = self.pad()[0].len() as i32;
        let top = m.y + DISPLAY_H;
        let w = (m.w - 2 * pad - (cols - 1) * gap) / cols;
        let h = (m.bottom() - pad - top - 4 * gap) / 5;
        let x = m.x + pad + col as i32 * (w + gap);
        let y = top + row as i32 * (h + gap);
        // The wide zero: the key after it is a blank.
        if self.pad()[row].get(col + 1).is_some_and(|(l, _)| l.is_empty()) {
            return Rect::new(x, y, 2 * w + gap, h);
        }
        Rect::new(x, y, w, h)
    }

    fn hot_at(&self, area: Rect, ax: i32, ay: i32) -> Option<Hot> {
        let mr = Self::mode_rect(area);
        if mr.contains(ax, ay) {
            return ui::segments(mr, 2).iter().position(|r| r.contains(ax, ay)).map(Hot::Mode);
        }
        if !self.history.is_empty() && Self::clear_history_rect(area).contains(ax, ay) {
            return Some(Hot::ClearHistory);
        }
        if self.memory != 0 && Self::clear_memory_rect(area).contains(ax, ay) {
            return Some(Hot::ClearMemory);
        }
        let hr = self.history_rect(area);
        if hr.contains(ax, ay) {
            let k = ((ay - hr.y + self.history_scroll) / HISTORY_ROW) as usize;
            return (k < self.history.len()).then_some(Hot::History(k));
        }
        for (r, row) in self.pad().iter().enumerate() {
            for (c, (label, _)) in row.iter().enumerate() {
                if !label.is_empty() && self.key_rect(area, r, c).contains(ax, ay) {
                    return Some(Hot::Key(r, c));
                }
            }
        }
        None
    }

    fn lit(&mut self, k: K) {
        let at =
            self.pad().iter().enumerate().find_map(|(r, row)| row.iter().position(|(l, kk)| *kk == k && !l.is_empty()).map(|c| (r, c)));
        if let Some(at) = at {
            self.flash = Some((at, Anim::new(180)));
        }
    }

    fn set_mode(&mut self, sci: bool) {
        if self.sci != sci {
            self.sci = sci;
            self.flash = None;
            self.save();
        }
    }

    // ---- Drawing ------------------------------------------------------

    fn draw_sidebar(&self, c: &mut Canvas, area: Rect) {
        let k = ui::kit();
        let hover = match self.hot {
            Some(Hot::Mode(i)) => Some(i),
            _ => None,
        };
        ui::segmented_hover(c, Self::mode_rect(area), &["Base", "Scientifica"], self.sci as usize, hover);
        k.caps(c, Font::Caps, area.x + 24, area.y + 80, "Cronologia", 2, ui::text_faint());
        let hr = self.history_rect(area);
        if self.history.is_empty() {
            k.text_fit(c, Font::Small, area.x + 24, hr.y + 18, SIDEBAR - 48, "I calcoli fatti compaiono qui:", ui::text_faint());
            k.text_fit(c, Font::Small, area.x + 24, hr.y + 38, SIDEBAR - 48, "un clic riprende il risultato.", ui::text_faint());
        } else {
            let saved = c.clip();
            c.set_clip(saved.intersect(&hr));
            for (i, (e, r)) in self.history.iter().enumerate() {
                let row = self.history_row(area, i);
                if row.bottom() < hr.y || row.y > hr.bottom() {
                    continue;
                }
                if self.hot == Some(Hot::History(i)) {
                    c.fill_round(row, 14, ui::hover());
                }
                k.text_fit(c, Font::Small, row.x + 14, row.y + 15, row.w - 28, e, ui::text_dim());
                k.text_fit(c, Font::Strong, row.x + 14, row.y + 35, row.w - 28, &format!("= {}", format(*r, 14)), ui::text());
            }
            c.set_clip(saved);
            ui::button(c, Self::clear_history_rect(area), "Cancella la cronologia", false, self.hot == Some(Hot::ClearHistory));
        }
        if self.memory != 0 {
            let m = Self::memory_rect(area);
            ui::well_pane(c, m, 16);
            k.caps(c, Font::Caps, m.x + 14, m.y + 18, "Memoria", 2, ui::text_faint());
            k.text_fit(c, Font::Strong, m.x + 14, m.y + 40, m.w - 64, &format(self.memory, 14), ui::text());
            let x = Self::clear_memory_rect(area);
            if self.hot == Some(Hot::ClearMemory) {
                c.fill_round(x, x.h / 2, ui::DANGER_FILL);
                k.icon_mid(c, "x", 14, x.x + x.w / 2, x.y + x.h / 2, ui::DANGER_TEXT);
            } else {
                k.icon_mid(c, "x", 14, x.x + x.w / 2, x.y + x.h / 2, ui::text_dim());
            }
        }
    }

    fn draw_main(&self, c: &mut Canvas, area: Rect) {
        let k = ui::kit();
        let m = Self::main(area);
        k.text_mid(c, Font::Strong22, m.x + 22, m.y + 30, "Calcolatrice", ui::text());
        let mut sub = String::from(if self.sci { "Scientifica" } else { "Base" });
        if self.memory != 0 {
            sub.push_str(" · M");
        }
        k.text_mid(c, Font::Small, m.x + 22, m.y + 52, &sub, ui::text_dim());
        // The expression, and the number.
        let expr = self.expression();
        let ew = m.w - 44;
        if !expr.is_empty() {
            let mut e = expr.as_str();
            // The end of a long one.
            while text::width(Font::Text20, e) > ew && e.len() > 1 {
                let mut i = 1;
                while !e.is_char_boundary(i) {
                    i += 1;
                }
                e = &e[i..];
            }
            text::draw_right(c, Font::Text20, m.right() - 22, m.y + 80, e, ui::text_dim());
        }
        let shown = self.display();
        // The big face has only figures: words in the title's.
        let faces: &[Font] = if self.error.is_some() { &[Font::Title, Font::Heading] } else { &[Font::Clock, Font::Title, Font::Heading] };
        let font = faces.iter().copied().find(|&f| text::width(f, &shown) <= m.w - 44).unwrap_or(Font::Heading);
        let (lh, _) = text::metrics(font);
        let ink = if self.error.is_some() { ui::RED } else { ui::text() };
        text::draw_right(c, font, m.right() - 22, m.y + DISPLAY_H - 14 - lh, &shown, ink);
        // The keys.
        let active = match (self.tokens.last(), &self.cur) {
            (Some(Tok::Op(o)), Cur::None) => Some(*o),
            _ => None,
        };
        let font = if self.sci { Font::Strong18 } else { Font::Heading };
        let (lh, _) = text::metrics(font);
        for (r, row) in self.pad().iter().enumerate() {
            for (col, (label, key)) in row.iter().enumerate() {
                if label.is_empty() {
                    continue;
                }
                let rect = self.key_rect(area, r, col);
                let on = matches!(key, K::Op(o) if active == Some(*o));
                // The light theme turns the pad over: white keys, the
                // operations black.
                let (mut bg, fg) = match (look(*key), ui::is_light()) {
                    (Look::Op, false) if on => (0xFF4A_4A53, 0xFFFF_FFFF),
                    (Look::Op, true) if on => (0xFFFF_FFFF, 0xFF1D_1D1F),
                    (Look::Op, _) => (ui::accent(), ui::ink()),
                    (Look::Sci, _) if on => (ui::accent(), ui::ink()),
                    (Look::Func, false) => (0xFFA5_A5AA, 0xFF1C_1C1E),
                    (Look::Func, true) => (0xFFD4_D4D8, 0xFF1C_1C1E),
                    (Look::Digit, false) => (0xFF4A_4A50, 0xFFFF_FFFF),
                    (Look::Digit, true) => (0xFFFF_FFFF, 0xFF1D_1D1F),
                    (Look::Sci, false) => (0xFF30_3036, 0xFFFF_FFFF),
                    (Look::Sci, true) => (0xFFEB_EBEF, 0xFF1D_1D1F),
                };
                let label = if *key == K::Clear && matches!(self.cur, Cur::Typing(_)) { "C" } else { label };
                if self.hot == Some(Hot::Key(r, col)) {
                    bg = crate::gui::gfx::blend(bg, if ui::is_light() { 0xFF80_8088 } else { 0xFFFF_FFFF }, 40);
                }
                if let Some((at, a)) = &self.flash {
                    if *at == (r, col) {
                        bg = crate::gui::gfx::blend(bg, 0xFFFF_FFFF, 140 - a.t() * 140 / 1000);
                    }
                }
                c.fill_round(rect, rect.h.min(rect.w) / 2, bg);
                let wide = rect.w > rect.h * 3 / 2 && *key == K::Digit(0);
                // The wide zero's figure sits over the first of its two places.
                let cx = if wide { rect.x + rect.w / 4 } else { rect.x + rect.w / 2 };
                if let Some(icon) = key_icon(*key) {
                    k.icon_mid(c, icon, 18, cx, rect.y + rect.h / 2, fg);
                } else {
                    text::draw_centered(c, font, cx, rect.y + (rect.h - lh) / 2, label, fg);
                }
            }
        }
    }
}

impl App for Calculator {
    fn menus(&self) -> alloc::vec::Vec<crate::gui::wm::Menu> {
        use crate::dev::input::Key as K;
        use crate::gui::wm as m;
        alloc::vec![
            m::Menu::new(
                "Modifica",
                alloc::vec![
                    m::item("Copia il risultato", "copy", m::ctrl(K::Char('c'))),
                    m::item("Incolla", "clipboard", m::ctrl(K::Char('v'))),
                    m::line(),
                    m::item("Cancella", "eraser", m::key(K::Escape))
                ]
            ),
            m::Menu::new(
                "Vista",
                alloc::vec![m::item("Base", "calculator", m::ctrl(K::Char('1'))), m::item("Scientifica", "sigma", m::ctrl(K::Char('2')))]
            ),
            m::Menu::new(
                "Memoria",
                alloc::vec![
                    m::item("Aggiungi (M+)", "plus", m::key(K::Char('m'))),
                    m::item("Sottrai (M−)", "memory-stick", m::key(K::Char('n'))),
                    m::item("Richiama (MR)", "memory-stick", m::key(K::Char('r')))
                ]
            )
        ]
    }

    fn title(&self) -> String {
        String::from("Calcolatrice")
    }

    fn icon(&self) -> &str {
        "calculator"
    }

    fn kind(&self) -> &'static str {
        "calculator"
    }

    fn size(&self) -> (i32, i32) {
        (720, 580)
    }

    fn resizable(&self) -> bool {
        true
    }

    fn sidebar(&self) -> i32 {
        SIDEBAR
    }

    fn draw(&mut self, c: &mut Canvas, area: Rect, _blur: &Canvas, _focused: bool) {
        self.last_area = area;
        let max = (self.history.len() as i32 * HISTORY_ROW - self.history_rect(area).h).max(0);
        self.history_scroll = self.history_scroll.clamp(0, max);
        self.draw_sidebar(c, area);
        self.draw_main(c, area);
    }

    fn press(&mut self, x: i32, y: i32, _double: bool, area: Rect) -> Action {
        let (ax, ay) = (area.x + x, area.y + y);
        match self.hot_at(area, ax, ay) {
            Some(Hot::Mode(i)) => self.set_mode(i == 1),
            Some(Hot::Key(r, col)) => {
                let k = self.pad()[r][col].1;
                self.press_key(k);
                self.flash = Some(((r, col), Anim::new(180)));
            }
            Some(Hot::History(i)) => {
                if let Some(&(_, v)) = self.history.get(i) {
                    self.error = None;
                    self.done = None;
                    self.cur = Cur::Value(v);
                }
            }
            Some(Hot::ClearHistory) => {
                self.history.clear();
                self.save();
            }
            Some(Hot::ClearMemory) => {
                self.memory = 0;
                self.save();
            }
            None => return Action::None,
        }
        Action::Redraw
    }

    fn hover(&mut self, at: Option<(i32, i32)>, area: Rect) -> bool {
        let h = at.and_then(|(x, y)| self.hot_at(area, area.x + x, area.y + y));
        let changed = h != self.hot;
        self.hot = h;
        changed
    }

    fn scroll(&mut self, lines: i32) -> bool {
        let old = self.history_scroll;
        let max = (self.history.len() as i32 * HISTORY_ROW - self.history_rect(self.last_area).h).max(0);
        self.history_scroll = (self.history_scroll + lines * HISTORY_ROW).clamp(0, max);
        old != self.history_scroll
    }

    fn key(&mut self, ev: KeyEvent) -> Action {
        if ev.ctrl {
            match ev.key {
                Key::Char('1') => self.set_mode(false),
                Key::Char('2') => self.set_mode(true),
                Key::Char('c' | 'C') => ui::copy(&self.display()),
                Key::Char('v' | 'V') => match pasted(&ui::paste()) {
                    Some(s) => {
                        self.error = None;
                        self.done = None;
                        self.cur = Cur::Typing(s);
                    }
                    None => return Action::None,
                },
                _ => return Action::None,
            }
            return Action::Redraw;
        }
        let k = match ev.key {
            Key::Char(d @ '0'..='9') => K::Digit(d as u8 - b'0'),
            Key::Char(',' | '.') => K::Comma,
            Key::Char('+') => K::Op(Op::Add),
            Key::Char('-') => K::Op(Op::Sub),
            Key::Char('*' | 'x' | 'X') => K::Op(Op::Mul),
            Key::Char('/' | ':') => K::Op(Op::Div),
            Key::Char('^') => K::Op(Op::Pow),
            Key::Char('(') => K::Open,
            Key::Char(')') => K::Close,
            Key::Char('%') => K::Percent,
            Key::Char('!') => K::Factorial,
            Key::Char('m' | 'M') => K::MemAdd,
            Key::Char('n' | 'N') => K::MemSub,
            Key::Char('r' | 'R') => K::MemRecall,
            Key::Char('p' | 'P') => K::Pi,
            Key::Char('=') | Key::Enter => K::Equals,
            Key::Escape | Key::Delete => K::Clear,
            Key::Backspace => {
                if self.error.is_some() {
                    self.error = None;
                } else {
                    self.backspace();
                }
                return Action::Redraw;
            }
            _ => return Action::None,
        };
        self.press_key(k);
        self.lit(k);
        Action::Redraw
    }

    fn animating(&self) -> bool {
        self.flash.as_ref().is_some_and(|(_, a)| !a.done())
    }

    fn frame(&mut self) -> bool {
        if self.flash.as_ref().is_some_and(|(_, a)| a.done()) {
            self.flash = None;
        }
        true
    }
}
