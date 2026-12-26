//! Bounded evaluator for a small set of inline assignments. No native host bindings.
use std::collections::HashMap;
#[derive(Clone, Debug)]
enum Value {
    Num(f64),
    Str(String),
}
impl Value {
    fn text(&self) -> String {
        match self {
            Self::Num(n) => n.to_string(),
            Self::Str(s) => s.clone(),
        }
    }
}
#[derive(Default)]
pub struct Scripts {
    vars: HashMap<String, Value>,
    pub text: HashMap<String, String>,
}
fn quoted(s: &str) -> Option<&str> {
    if s.len() < 2 {
        return None;
    }
    let q = s.chars().next()?;
    if q != '\'' && q != '"' {
        return None;
    }
    let body = s.strip_prefix(q)?.strip_suffix(q)?;
    (!body.contains(q) && !body.contains('\\')).then_some(body)
}
impl Scripts {
    fn expr(&self, s: &str, depth: u8) -> Option<Value> {
        if depth > 16 || s.len() > 2048 {
            return None;
        }
        let s = s.trim();
        if let Some(v) = quoted(s) {
            return Some(Value::Str(v.into()));
        }
        if let Ok(n) = s.parse::<f64>() {
            return Some(Value::Num(n));
        }
        if let Some(v) = self.vars.get(s) {
            return Some(v.clone());
        }
        let (mut q, mut level) = (None, 0i32);
        let mut op = None;
        for (i, c) in s.char_indices() {
            if q == Some(c) {
                q = None;
                continue;
            }
            if q.is_some() {
                continue;
            }
            match c {
                '\'' | '"' => q = Some(c),
                '(' => level += 1,
                ')' => level -= 1,
                '+' | '-' | '*' | '/' if i > 0 && level == 0 => {
                    let prec = if matches!(c, '+' | '-') { 1 } else { 2 };
                    if op.is_none_or(|(p, _, _)| prec <= p) {
                        op = Some((prec, i, c))
                    }
                }
                _ => {}
            }
        }
        if let Some((_, i, c)) = op {
            let a = self.expr(&s[..i], depth + 1)?;
            let b = self.expr(&s[i + 1..], depth + 1)?;
            return match (a, b) {
                (Value::Num(x), Value::Num(y)) => Some(Value::Num(match c {
                    '+' => x + y,
                    '-' => x - y,
                    '*' => x * y,
                    _ => x / y,
                })),
                (x, y) if c == '+' => {
                    let z = x.text() + &y.text();
                    (z.len() < 4096).then_some(Value::Str(z))
                }
                _ => None,
            };
        }
        self.expr(s.strip_prefix('(')?.strip_suffix(')')?, depth + 1)
    }
    pub fn run(&mut self, src: &str) {
        for stmt in src.split(';').take(128) {
            let Some((lhs, rhs)) = stmt.trim().split_once('=') else {
                continue;
            };
            let Some(v) = self.expr(rhs, 0) else { continue };
            let name = lhs.trim();
            if let Some(target) = name
                .strip_suffix(".textContent")
                .or_else(|| name.strip_suffix(".innerText"))
            {
                let id = target
                    .strip_prefix("document.getElementById(")
                    .and_then(|s| s.strip_suffix(')'))
                    .and_then(|s| quoted(s.trim()))
                    .or_else(|| {
                        target
                            .strip_prefix("document.querySelector(")
                            .and_then(|s| s.strip_suffix(')'))
                            .and_then(|s| quoted(s.trim()))
                            .and_then(|v| v.strip_prefix('#'))
                    });
                if let Some(key) =
                    id.filter(|k| !k.is_empty() && k.len() < 128 && self.text.len() < 128)
                {
                    self.text.insert(key.into(), v.text());
                }
            } else if let Some(key) = ["let ", "const ", "var "]
                .iter()
                .find_map(|k| name.strip_prefix(k))
            {
                if key.len() < 64 && self.vars.len() < 128 {
                    self.vars.insert(key.trim().into(), v);
                }
            }
        }
    }
}
#[test]
fn limited() {
    let mut s = Scripts::default();
    s.run("const n=3*4+2;document.querySelector('#a').textContent='Total '+n;document.getElementById('b').innerText=(2+3)*2;");
    assert_eq!(s.text["a"], "Total 14");
    assert_eq!(s.text["b"], "10");
}
