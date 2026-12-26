use crate::engine::Style;
#[derive(Default)]
pub struct Sheet(Vec<(u8, String, String)>);
impl Sheet {
    pub fn append(&mut self, mut other: Sheet) {
        self.0.append(&mut other.0);
        self.0.sort_by_key(|x| x.0)
    }
    pub fn read(&mut self, src: &str) {
        let mut cleaned = String::new();
        let mut part = src;
        while let Some((head, tail)) = part.split_once("/*") {
            cleaned.push_str(head);
            part = tail.split_once("*/").map_or("", |p| p.1)
        }
        cleaned.push_str(part);
        for rule in cleaned.split('}') {
            let Some((selectors, body)) = rule.split_once('{') else {
                continue;
            };
            if body.len() > 2048 || body.contains('{') {
                continue;
            }
            for entry in selectors.split(',') {
                if self.0.len() >= 512 {
                    return;
                }
                let sel = entry.trim();
                if sel.is_empty() || sel.len() > 100 || sel.contains(char::is_whitespace) {
                    continue;
                }
                let weight = if sel.contains('#') {
                    3
                } else if sel.contains('.') {
                    2
                } else if sel == "*" {
                    0
                } else {
                    1
                };
                self.0.push((weight, sel.into(), body.into()));
            }
        }
        self.0.sort_by_key(|r| r.0)
    }
    pub fn apply(&self, tag: &str, id: &str, classes: &str, s: &mut Style) {
        for (_, sel, body) in &self.0 {
            let hits = if let Some((n, i)) = sel.split_once('#') {
                (n.is_empty() || n == tag) && !id.is_empty() && id == i
            } else if let Some((n, c)) = sel.split_once('.') {
                (n.is_empty() || n == tag) && classes.split_whitespace().take(32).any(|x| x == c)
            } else {
                sel == "*" || sel == tag
            };
            if hits {
                set(s, body)
            }
        }
    }
}
fn color(v: &str) -> Option<u32> {
    let v = v.to_ascii_lowercase();
    let hex = match v.as_str() {
        "red" => "ff0000",
        "green" => "008000",
        "blue" => "0000ff",
        "white" => "ffffff",
        "black" => "000000",
        "teal" => "008080",
        "gray" => "808080",
        _ => v.strip_prefix('#')?,
    };
    let hex = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        hex.into()
    };
    if hex.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(&hex, 16).ok()?;
    Some((n & 255) << 16 | (n & 65280) | n >> 16)
}
pub fn set(s: &mut Style, body: &str) {
    for pair in body.split(';') {
        if let Some((k, v)) = pair.split_once(':') {
            match (k.trim(), v.trim()) {
                ("color", v) => s.color = color(v).or(s.color),
                ("background" | "background-color", v) => s.bg = color(v).or(s.bg),
                ("font-weight", "bold" | "600" | "700" | "800" | "900") => s.bold = true,
                ("font-weight", "normal" | "400") => s.bold = false,
                ("font-style", v) => s.italic = v == "italic",
                ("text-decoration", v) => s.underline = v == "underline",
                ("display", "grid" | "flex") => s.flex = true,
                ("grid-template-columns", v) => {
                    s.columns = if let Some(rep) = v.strip_prefix("repeat(") {
                        rep.split(',')
                            .next()
                            .and_then(|v| v.trim().parse::<usize>().ok())
                            .unwrap_or(1)
                    } else {
                        v.split_whitespace().count()
                    }
                    .clamp(1, 12)
                }
                ("gap" | "column-gap", v) => {
                    s.gap = v
                        .trim_end_matches("px")
                        .parse::<i32>()
                        .unwrap_or(10)
                        .clamp(0, 48)
                }
                ("flex-direction", "column") => s.columns = 1,
                ("display", "none") | ("visibility", "hidden") => s.hide = true,
                ("font-size", v) => {
                    let size = if let Some(px) = v.strip_suffix("px") {
                        px.parse::<f32>().ok()
                    } else if let Some(em) = v.strip_suffix("em") {
                        em.trim_end_matches('r').parse::<f32>().ok().map(|x| {
                            x * if v.ends_with("rem") {
                                18.0
                            } else {
                                s.size as f32
                            }
                        })
                    } else {
                        None
                    };
                    if let Some(x) = size {
                        s.size = (x as i32).clamp(10, 64)
                    }
                }
                _ => {}
            }
        }
    }
}
#[test]
fn cascade() {
    let mut css = Sheet::default();
    css.read("/*a*/#main{color:#abc} div.a {color:red;font-weight:bold} div {color:blue}");
    let mut s = Style::default();
    css.apply("div", "main", "a b", &mut s);
    assert_eq!(s.color, Some(0xccbbaa));
    assert!(s.bold)
}
